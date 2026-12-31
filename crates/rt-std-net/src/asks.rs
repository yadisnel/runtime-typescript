//! The operations of `dns`.

use std::net::IpAddr;

use rt_abi::calls::{Answer, Arguments};

use crate::calls::Given;
use crate::dns::message::{Data, Type};
use crate::dns::{Error, Family};
use crate::names;
use crate::socket::split_zone;

/// The types in the order of `std/net/dns.ts`.
const TYPES: [Type; 6] = [Type::A, Type::Aaaa, Type::Cname, Type::Mx, Type::Txt, Type::Srv];

fn texts<T: ToString>(all: &[T]) -> Answer {
    Answer::of_texts(all.iter().map(ToString::to_string).collect())
}

pub(crate) async fn lookup(mut given: Arguments) -> Given {
    let host = given.text();
    let family = match given.number() {
        4 => Some(Family::V4),
        6 => Some(Family::V6),
        _ => None,
    };
    if split_zone(&host).is_some() && family != Some(Family::V4) {
        return Ok(texts(&[host]));
    }
    names::lookup(&host, family).await.map(|found| texts(&found))
}

pub(crate) async fn reverse(mut given: Arguments) -> Given {
    let text = given.text();
    let address: IpAddr = text.parse().map_err(|_| Error::NotFound(text))?;
    names::reverse(address).await.map(|found| texts(&found))
}

/// Gives the seconds that the records are still current. Then each record adds its text, and its numbers: the priority of
/// `MX`; the port, the priority and the weight of `SRV`; how many texts it has for `TXT`; none for the others.
pub(crate) async fn resolve(mut given: Arguments) -> Given {
    let host = given.text();
    let kind = given.given::<usize>().and_then(|at| TYPES.get(at).copied());
    let found = names::resolve(&host, kind.ok_or(Error::NotFound(host.clone()))?).await?;
    let mut answer = Answer::of_numbers(vec![found.ttl.into()]);
    for record in found.records {
        match record {
            Data::Address(address) => answer.texts.push(address.to_string()),
            Data::Name(name) => answer.texts.push(name.to_string()),
            Data::Mail { priority, exchange } => {
                answer.numbers.push(priority.into());
                answer.texts.push(exchange.to_string());
            }
            Data::Service { priority, weight, port, target } => {
                answer.numbers.extend([port, priority, weight].map(i64::from));
                answer.texts.push(target.to_string());
            }
            Data::Text(parts) => {
                answer.numbers.push(i64::try_from(parts.len()).unwrap_or(i64::MAX));
                answer.texts.extend(parts.iter().map(|part| String::from_utf8_lossy(part).into_owned()));
            }
        }
    }
    Ok(answer)
}
