//! `rt completions`: the scripts are made from the table of commands, so they offer what `rt` takes.

use std::fmt::Write as _;

use rt_project::templates;

use crate::args::{GLOBAL, Invocation, UsageError};
use crate::commands::{COMMANDS, CommandSpec, OptionSpec, Output};

/// Prints the script of a shell.
pub fn run(invocation: &Invocation) -> Output {
    let shell = invocation.arguments.first().map_or("", String::as_str);
    match shell {
        "bash" => Output::text(format!("{BASH_START}{}{BASH_END}", body(BASH_LOOP))),
        "zsh" => Output::text(format!("{ZSH_START}{}{ZSH_END}", body(ZSH_LOOP))),
        "fish" => Output::text(fish()),
        _ => {
            let message = format!("`rt completions` needs the shell: {}", invocation.command.usage.replace('|', ", "));
            Output::usage(&UsageError { message, command: Some(invocation.command.name) })
        }
    }
}

/// What bash runs to offer the words that start as the one being written.
const BASH_START: &str = r#"# Completions of rt for bash. In ~/.bashrc: eval "$(rt completions bash)"
_rt_offer() {
  COMPREPLY=($(compgen -W "$*" -- "$current"))
}
_rt() {
  local command="" skip="" word i
  local current="${COMP_WORDS[COMP_CWORD]}" previous="${COMP_WORDS[COMP_CWORD-1]}"
  COMPREPLY=()
"#;
const BASH_LOOP: &str = "for ((i = 1; i < COMP_CWORD; i++)); do\n    word=\"${COMP_WORDS[i]}\"";
const BASH_END: &str = "}\ncomplete -o default -F _rt rt\n";

const ZSH_START: &str = r#"#compdef rt
# Completions of rt for zsh. In ~/.zshrc: eval "$(rt completions zsh)"
_rt_offer() {
  compadd -- "$@"
}
_rt() {
  local command="" skip="" word i
  local current="${words[CURRENT]}" previous="${words[CURRENT-1]}"
"#;
const ZSH_LOOP: &str = "for ((i = 2; i < CURRENT; i++)); do\n    word=\"${words[i]}\"";
const ZSH_END: &str = r#"}
if [ "${funcstack[1]}" = "_rt" ]; then
  _rt "$@"
else
  compdef _rt rt
fi
"#;

/// The part that bash and zsh read alike: the command among the words, and what to offer after them.
fn body(words: &str) -> String {
    let taking: Vec<&str> = options().filter(|(_, option)| option.value.is_some()).map(|(_, o)| o.name).collect();
    let mut out = format!(
        "  {words}
    if [ -n \"$skip\" ]; then
      skip=\"\"
      continue
    fi
    case \"$word\" in
      {}) skip=1 ;;
      -*) ;;
      *) command=\"$word\"; break ;;
    esac
  done
  case \"$command $previous\" in\n",
        unique(taking).join(" | ")
    );
    for (command, option) in options() {
        let Some(values) = option.value.map(|form| values(option, form)) else { continue };
        let owner = command.map_or("*\"".to_owned(), |spec| format!("\"{}", spec.name));
        let offer = if values.is_empty() { String::new() } else { format!("_rt_offer {}; ", values.join(" ")) };
        let _ = writeln!(out, "    {owner} {}\") {offer}return ;;", option.name);
    }
    out.push_str("  esac\n  case \"$command $current\" in\n");
    let names = |options: &[OptionSpec]| options.iter().flat_map(|option| [" ", option.name]).collect::<String>();
    for spec in COMMANDS {
        let _ = writeln!(out, "    \"{} -\"*) _rt_offer{}{} ;;", spec.name, names(spec.options), names(GLOBAL));
    }
    let _ = writeln!(out, "    \" -\"*) _rt_offer{} --version ;;", names(GLOBAL));
    for (spec, words) in COMMANDS.iter().map(|spec| (spec, arguments(spec))).filter(|(_, words)| !words.is_empty()) {
        let _ = writeln!(out, "    \"{} \"*) _rt_offer {} ;;", spec.name, words.join(" "));
    }
    let _ = writeln!(out, "    \" \"*) _rt_offer {} ;;\n  esac", commands().join(" "));
    out
}

/// Every option with its command; none for those that every command takes.
fn options() -> impl Iterator<Item = (Option<&'static CommandSpec>, &'static OptionSpec)> {
    let own = COMMANDS.iter().flat_map(|spec| spec.options.iter().map(move |option| (Some(spec), option)));
    own.chain(GLOBAL.iter().map(|option| (None, option)))
}

fn unique(mut names: Vec<&str>) -> Vec<&str> {
    names.sort_unstable();
    names.dedup();
    names
}

fn commands() -> Vec<&'static str> {
    COMMANDS.iter().map(|spec| spec.name).collect()
}

/// The values of an option that takes one of a few words.
fn values(option: &OptionSpec, form: &'static str) -> Vec<&'static str> {
    if option.name == "--template" {
        return templates::ALL.iter().map(|template| template.name).collect();
    }
    if form.contains('|') { form.split('|').collect() } else { Vec::new() }
}

/// The arguments of a command that takes one of a few words.
fn arguments(spec: &CommandSpec) -> Vec<&'static str> {
    match spec.usage {
        "[command]" => commands(),
        usage if usage.starts_with(['[', '<']) || usage.is_empty() => Vec::new(),
        // What follows the word is of the person: `new <name>`.
        usage => usage.split_whitespace().next().into_iter().flat_map(|words| words.split('|')).collect(),
    }
}

fn fish() -> String {
    let mut out =
        "# Completions of rt for fish. In ~/.config/fish/config.fish: rt completions fish | source\n".to_owned();
    for spec in COMMANDS {
        let _ =
            writeln!(out, "complete -c rt -n __fish_use_subcommand -f -a {} -d {}", spec.name, quoted(spec.summary));
        let words = arguments(spec);
        if !words.is_empty() {
            let _ = writeln!(out, "complete -c rt -n {} -f -a {}", after(spec), quoted(&words.join(" ")));
        }
    }
    for (command, option) in options() {
        let owner = command.map(|spec| format!(" -n {}", after(spec))).unwrap_or_default();
        let name = option
            .name
            .strip_prefix("--")
            .map_or_else(|| format!("-s {}", option.name.trim_start_matches('-')), |long| format!("-l {long}"));
        let value = match option.value.map(|form| values(option, form)) {
            None => String::new(),
            Some(words) if words.is_empty() => " -r".to_owned(),
            Some(words) => format!(" -x -a {}", quoted(&words.join(" "))),
        };
        let _ = writeln!(out, "complete -c rt{owner} {name}{value} -d {}", quoted(option.help));
    }
    out
}

/// The condition of fish that the command has been written.
fn after(spec: &CommandSpec) -> String {
    quoted(&format!("__fish_seen_subcommand_from {}", spec.name))
}

/// A text between the single quotes of fish.
fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'"))
}
