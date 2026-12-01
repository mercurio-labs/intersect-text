// Independent verification with the pinned Pilot runtime.
import com.google.gson.GsonBuilder;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import org.eclipse.emf.common.util.URI;
import org.eclipse.xtext.linking.lazy.LazyLinkingResource;
import org.eclipse.xtext.resource.XtextResourceSet;

/** Report each parser error's message and source range in UTF-16 units. */
class PilotSyntaxRanges {
    record SyntaxIssue(String message, int utf16Start, int utf16End) {}
    record Observation(String file, List<SyntaxIssue> syntax) {}

    public static void main(String[] args) throws Exception {
        if (args.length != 1) {
            throw new IllegalArgumentException("Usage: PilotSyntaxRanges CONTROLS");
        }
        var injector = PilotOracle.setup();
        var gson = new GsonBuilder().disableHtmlEscaping().create();
        try (var files = Files.list(Path.of(args[0]))) {
            for (var file : files.filter(Files::isRegularFile).sorted().toList()) {
                var name = file.getFileName().toString();
                if (!name.endsWith(".kerml") && !name.endsWith(".sysml")) continue;
                var set = injector.getInstance(XtextResourceSet.class);
                var uri = URI.createFileURI(file.toAbsolutePath().toString());
                var resource = (LazyLinkingResource) set.getResource(uri, true);
                var issues = new ArrayList<SyntaxIssue>();
                for (var node : resource.getParseResult().getSyntaxErrors()) {
                    issues.add(new SyntaxIssue(node.getSyntaxErrorMessage().getMessage(),
                        node.getOffset(), node.getEndOffset()));
                }
                System.out.println(gson.toJson(new Observation(name, issues)));
                resource.unload();
            }
        }
    }
}
