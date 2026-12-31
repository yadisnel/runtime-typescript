//! The events of an element, whose `currentTarget` has the type of the element.

use crate::support::{client, text, with_errors};

const IMPORTS: &str = "import { type JSX, signal } from \"rt:ui\";\n";

/// The messages of the type errors of an island that shows `element`.
fn wrong(element: &str) -> Vec<String> {
    let code = format!("{IMPORTS}export const A = (): JSX.Element => {element};\nexport const all = signal(0);\n");
    with_errors(&[("a.tsx", &code)]).diagnostics.into_iter().map(|found| found.message).collect()
}

#[test]
fn a_handler_reads_its_field() {
    let code = format!(
        "{IMPORTS}\
         export function Fields(): JSX.Element {{\n\
           const [shown, show] = signal(\"\");\n\
           const write = (event: JSX.TargetInputEvent<HTMLInputElement>): void => show(event.currentTarget.value);\n\
           const names = (files: FileList | null): string => files === null ? \"\" : files.item(0)?.name ?? \"\";\n\
           return <form onSubmit={{(event) => show(event.currentTarget.method)}}>\n\
             <input value={{shown()}} onInput={{write}} />\n\
             <input type=\"number\" onInput={{(event) => show(String(event.currentTarget.valueAsNumber))}} />\n\
             <input type=\"checkbox\" onChange={{(event) => show(String(event.currentTarget.checked))}} />\n\
             <input type=\"file\" onChange={{(event) => show(names(event.currentTarget.files))}} />\n\
             <textarea onKeyUp={{(event) => show(event.key + event.currentTarget.value)}}></textarea>\n\
             <select onChange={{(event) => show(event.currentTarget.value)}}><option>a</option></select>\n\
             <button onClick={{(event) => show(event.currentTarget.name)}}>b</button>\n\
             <p onClick={{(event) => event.currentTarget.focus()}}>\n\
               <svg onClick={{(event) => event.currentTarget.blur()}} />\n\
             </p>\n\
           </form>;\n\
         }}\n"
    );
    let made = client(&[("fields.tsx", &code)], &["Fields"], false);
    assert_eq!(made.problems, []);
    let shown = text(&made, "fields.js");
    for read in ["valueAsNumber", "checked", "files", "value", "name", "method", "focus", "blur"] {
        assert!(shown.contains(&format!("event.currentTarget.{read}")), "{read}: {shown}");
    }
}

#[test]
fn a_handler_reads_nothing_that_its_element_does_not_have() {
    let none = |name: &str, element: &str| vec![format!("Property '{name}' does not exist on type '{element}'.")];
    for (element, expected) in [
        ("<div onClick={(event) => event.currentTarget.value}></div>", none("value", "HTMLElement")),
        ("<textarea onInput={(event) => event.currentTarget.checked} />", none("checked", "HTMLTextAreaElement")),
        ("<select onChange={(event) => event.currentTarget.files}></select>", none("files", "HTMLSelectElement")),
        ("<circle onClick={(event) => event.currentTarget.innerText} />", none("innerText", "SVGElement")),
        // The element where the event began may be another one.
        ("<input onInput={(event) => event.target?.value} />", none("value", "EventTarget")),
    ] {
        assert_eq!(wrong(element), expected, "{element}");
    }
    let of_select = "(event: JSX.TargetEvent<HTMLSelectElement>): void => { event.currentTarget.remove(0); }";
    assert_eq!(wrong(&format!("<input onChange={{{of_select}}} />")).len(), 1);
    assert_eq!(wrong(&format!("<select onChange={{{of_select}}}></select>")), Vec::<String>::new());
}

#[test]
fn each_event_has_what_the_browser_says_of_it() {
    let code = format!(
        "{IMPORTS}\
         export function Events(): JSX.Element {{\n\
           const [shown, show] = signal(\"\");\n\
           const drop = (event: JSX.TargetDragEvent<HTMLElement>): void => show(event.dataTransfer?.files.item(0)?.name ?? \"\");\n\
           return <section onDrop={{drop}} onDragOver={{(event) => event.preventDefault()}} title={{shown()}}>\n\
             <dialog onClose={{(event) => show(event.currentTarget.returnValue)}} onCancel={{() => show(\"no\")}}></dialog>\n\
             <textarea onPaste={{(event) => show(event.clipboardData?.getData(\"text/plain\") ?? \"\")}}></textarea>\n\
             <video onTimeUpdate={{(event) => show(String(event.currentTarget.currentTime))}}></video>\n\
             <p onWheel={{(event) => show(String(event.deltaY))}} onPointerCancel={{(event) => show(event.pointerType)}}\n\
               onTouchStart={{(event) => show(String(event.touches.item(0)?.clientX))}}\n\
               onTransitionEnd={{(event) => show(event.propertyName)}} onBeforeToggle={{(event) => show(event.newState)}}\n\
               onContextMenu={{(event) => show(String(event.button))}}>a</p>\n\
           </section>;\n\
         }}\n"
    );
    let made = client(&[("events.tsx", &code)], &["Events"], false);
    assert_eq!(made.problems, []);
    let shown = text(&made, "events.js");
    for name in ["drop", "dragover", "close", "cancel", "paste", "timeupdate", "wheel", "pointercancel", "beforetoggle"]
    {
        assert!(shown.contains(&format!("\"{name}\"")), "{name}: {shown}");
    }
}
