module ManifestCases
import lang::manifest::IO;
import Exception;

loc root = |project://manifest/|;
bool folded() = readManifest(root+"folded.txt") ==
    ("Manifest-Version":"1.0", "Project-Name":"Hello World", "Encoded":"é", "X-Duplicate":"last");
bool crOnly() = readManifest(root+"cr.txt") == ("Manifest-Version":"1.0", "Project-Name":"CR");
bool wholeBytes() = readManifest((root+"folded.txt")(0,2)) == readManifest(root+"folded.txt");
bool unterminated() = readManifest(root+"unterminated.txt") == ("Complete":"yes");
bool emptyFile() = readManifest(root+"empty.txt") == ();
bool rejects(str file) {
    try { readManifest(root+file); }
    catch IO(str _): return true;
    return false;
}
