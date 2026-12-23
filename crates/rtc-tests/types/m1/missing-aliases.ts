// An alias of a name nothing declares, which a list exports.
import Gone = Missing;
import Inner = Absent.Part;
export { Gone, Inner as Renamed };
