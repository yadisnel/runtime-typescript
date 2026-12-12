function optionalThis(this?: Context) {}
function initializedThis(this = value) {}
function optionalInitializedThis(this?: Context = value) {}
function nestedObject({ this  value: number) {}
}
const object = {
    get value(this?: Context) {
        return fallback;
    },
    set value(this?: Context, value: number) {}
};
type Signature = (this = fallback) => void;
