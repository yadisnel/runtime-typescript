function optionalThis(this?: Context) {}
function initializedThis(this = *alue) {}
function optionalInitializedThis(this?: Co„ntext = value) {}
function nestedObject({ this = value }) {}
function nestedArray([this = value]) {}
function misplacedThis(value: unknown, this: Context, this: OtherContext) {}
function misplacedIniti  get value(this?: Context) {
        return fallback;
    },
    set value(this?: Context, value: number) {}
};
type Signature = (this = fallback) => void;
