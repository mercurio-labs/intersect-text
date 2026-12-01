import java.io.ByteArrayInputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Map;
import org.eclipse.emf.common.util.URI;
import org.eclipse.xtext.EcoreUtil2;
import org.eclipse.xtext.common.types.JvmIdentifiableElement;
import org.eclipse.xtext.resource.XtextResource;
import org.eclipse.xtext.resource.XtextResourceSet;
import org.eclipse.xtext.xbase.XAbstractFeatureCall;
import org.eclipse.xtext.xbase.XAssignment;
import org.eclipse.xtext.xbase.XFeatureCall;
import org.eclipse.xtext.xbase.XMemberFeatureCall;
import org.eclipse.xtext.xbase.XbasePackage;
import org.eclipse.xtext.xbase.XbaseStandaloneSetup;

@SuppressWarnings("deprecation")
final class FeatureCallFlags {
    private static final XbasePackage META = XbasePackage.eINSTANCE;

    private static void print(XAbstractFeatureCall call, String phase) {
        var kind = call.eClass().getName();
        var feature = META.getXAbstractFeatureCall_Feature();
        var packageFlag = call.eClass().getEStructuralFeature("packageFragment");
        var typeFlag = call.eClass().getEStructuralFeature("typeLiteral");
        var staticFlag = call.eClass().getEStructuralFeature("staticWithDeclaringType");
        Object raw = call.eGet(feature, false);
        String target = switch (raw) {
            case null -> "-";
            case JvmIdentifiableElement element ->
                element.eIsProxy() ? "<proxy>" : element.getIdentifier();
            default -> throw new IllegalStateException("Unexpected feature target");
        };
        var packageFragment = packageFlag == null ? "-" : Boolean.toString(call.eIsSet(packageFlag));
        var typeLiteral = typeFlag == null ? "-" : Boolean.toString(call.eIsSet(typeFlag));
        var staticWithDeclaringType = staticFlag == null ? "-" : Boolean.toString(call.eIsSet(staticFlag));
        System.out.printf("%s\t%s\t%s\t%s\t%s\t%s\t%s%n", phase,
            kind, call.getConcreteSyntaxFeatureName(), packageFragment, typeLiteral,
            staticWithDeclaringType, target);
    }

    public static void main(String[] texts) throws Exception {
        var injector = new XbaseStandaloneSetup().createInjectorAndDoEMFRegistration();
        for (int index = 0; index < texts.length; index++) {
            var resources = injector.getInstance(XtextResourceSet.class);
            var resource = injector.getInstance(XtextResource.class);
            resource.setURI(URI.createURI("memory:/flags.xbase"));
            resources.getResources().add(resource);
            try (var stream = new ByteArrayInputStream(texts[index].getBytes(StandardCharsets.UTF_8))) {
                resource.load(stream, Map.of());
            }
            if (resource.getParseResult().hasSyntaxErrors()) {
                throw new IllegalArgumentException("Unexpected syntax error in " + texts[index]);
            }
            System.out.println("case\t" + index);
            var root = resource.getParseResult().getRootASTElement();
            var nodes = EcoreUtil2.getAllNonDerivedContents(root);
            var calls = new ArrayList<XAbstractFeatureCall>();
            if (root instanceof XAbstractFeatureCall call) {
                calls.add(call);
            }
            while (nodes.hasNext()) {
                if (nodes.next() instanceof XAbstractFeatureCall call) {
                    calls.add(call);
                }
            }
            calls.removeIf(call -> !(call instanceof XFeatureCall
                || call instanceof XMemberFeatureCall || call instanceof XAssignment));
            calls.forEach(call -> print(call, "initial"));
            calls.forEach(XAbstractFeatureCall::getFeature);
            calls.forEach(call -> print(call, "linked"));
            resource.relink();
            calls.forEach(call -> print(call, "reset"));
            calls.forEach(XAbstractFeatureCall::getFeature);
            calls.forEach(call -> print(call, "relinked"));
        }
    }
}
