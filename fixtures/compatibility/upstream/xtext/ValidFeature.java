import java.io.ByteArrayInputStream;
import java.nio.charset.StandardCharsets;
import java.util.Map;
import org.eclipse.emf.common.util.URI;
import org.eclipse.xtext.resource.XtextResourceSet;
import org.eclipse.xtext.resource.XtextResource;
import org.eclipse.xtext.xbase.XAbstractFeatureCall;
import org.eclipse.xtext.xbase.XConstructorCall;
import org.eclipse.xtext.xbase.XbaseFactory;
import org.eclipse.xtext.xbase.XbaseStandaloneSetup;

@SuppressWarnings("deprecation")
final class ValidFeature {
    static void print(String call, String input, String issue, boolean valid, String target) {
        System.out.printf("%s\t%s\t%s\t%s\t%s%n", call, input,
            issue == null ? "<null>" : issue, valid, target);
    }

    public static void main(String[] args) throws java.io.IOException {
        var factory = XbaseFactory.eINSTANCE;
        var feature = factory.createXFeatureCall();
        var constructor = factory.createXConstructorCall();
        for (var code : new String[] { null, "", " ", "link-error", null }) {
            feature.setInvalidFeatureIssueCode(code);
            constructor.setInvalidFeatureIssueCode(code);
            print("feature", "setter", feature.getInvalidFeatureIssueCode(), feature.isValidFeature(), "detached");
            print("constructor", "setter", constructor.getInvalidFeatureIssueCode(), constructor.isValidFeature(), "detached");
        }
        var injector = new XbaseStandaloneSetup().createInjectorAndDoEMFRegistration();
        for (var input : new String[] { "aNeverDeclaredName", "new ATypeThatDoesNotExist()" }) {
            var resources = injector.getInstance(XtextResourceSet.class);
            var resource = injector.getInstance(XtextResource.class);
            resource.setURI(URI.createURI("memory:/sample.xbase"));
            resources.getResources().add(resource);
            resource.load(new ByteArrayInputStream(input.getBytes(StandardCharsets.UTF_8)), Map.of());
            switch (resource.getContents().getFirst()) {
                case XAbstractFeatureCall call -> {
                    boolean result = call.isValidFeature();
                    var target = call.getFeature();
                    print("feature", input, call.getInvalidFeatureIssueCode(), result,
                        target == null || target.eIsProxy() ? "unresolved" : "resolved");
                }
                case XConstructorCall call -> {
                    boolean result = call.isValidFeature();
                    var target = call.getConstructor();
                    print("constructor", input, call.getInvalidFeatureIssueCode(), result,
                        target == null || target.eIsProxy() ? "unresolved" : "resolved");
                }
                default -> throw new IllegalArgumentException(input);
            }
        }
    }
}
