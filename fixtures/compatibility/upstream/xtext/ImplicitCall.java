import java.io.ByteArrayInputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Map;
import org.eclipse.emf.common.util.URI;
import org.eclipse.emf.ecore.EObject;
import org.eclipse.xtext.EcoreUtil2;
import org.eclipse.xtext.resource.XtextResource;
import org.eclipse.xtext.resource.XtextResourceSet;
import org.eclipse.xtext.xbase.XAbstractFeatureCall;
import org.eclipse.xtext.xbase.XExpression;
import org.eclipse.xtext.xbase.XbasePackage;
import org.eclipse.xtext.xbase.XbaseStandaloneSetup;

final class ImplicitCall {
    private static final XbasePackage META = XbasePackage.eINSTANCE;

    private static String target(XAbstractFeatureCall call) {
        var feature = call.getFeature();
        return feature == null ? "<null>" : feature.eIsProxy() ? "<proxy>" : feature.getIdentifier();
    }

    private static String child(XAbstractFeatureCall owner, XExpression expression, String field) {
        if (expression == null) {
            return "-";
        }
        if (expression.eContainer() != owner || !expression.eContainmentFeature().getName().equals(field)
                || !(expression instanceof XAbstractFeatureCall call)) {
            throw new IllegalStateException("Unexpected synthesized " + field);
        }
        return call.eClass().getName() + ":" + target(call);
    }

    private static String read(XAbstractFeatureCall call, boolean receiverFirst) {
        XExpression first;
        XExpression receiver;
        if (receiverFirst) {
            receiver = call.getImplicitReceiver();
            first = call.getImplicitFirstArgument();
        } else {
            first = call.getImplicitFirstArgument();
            receiver = call.getImplicitReceiver();
        }
        return String.join("\t", target(call),
            child(call, first, "implicitFirstArgument"), child(call, receiver, "implicitReceiver"));
    }

    private static void expectUnlinked(XAbstractFeatureCall call) {
        Object target = call.eGet(META.getXAbstractFeatureCall_Feature(), false);
        if (!(target instanceof EObject object) || !object.eIsProxy()
                || call.eIsSet(META.getXAbstractFeatureCall_ImplicitFirstArgument())
                || call.eIsSet(META.getXAbstractFeatureCall_ImplicitReceiver())) {
            throw new IllegalStateException("Expected a proxy without implicit containment");
        }
    }

    public static void main(String[] args) throws Exception {
        var injector = new XbaseStandaloneSetup().createInjectorAndDoEMFRegistration();
        for (int i = 0; i < args.length; i += 2) {
            var resources = injector.getInstance(XtextResourceSet.class);
            var resource = injector.getInstance(XtextResource.class);
            resource.setURI(URI.createURI("memory:/implicit.xbase"));
            resources.getResources().add(resource);
            try (var stream = new ByteArrayInputStream(args[i].getBytes(StandardCharsets.UTF_8))) {
                resource.load(stream, Map.of());
            }
            if (resource.getParseResult().hasSyntaxErrors()) {
                throw new IllegalArgumentException("Unexpected syntax error in " + args[i]);
            }
            var root = resource.getParseResult().getRootASTElement();
            var calls = new ArrayList<XAbstractFeatureCall>();
            if (root instanceof XAbstractFeatureCall call) {
                calls.add(call);
            }
            EcoreUtil2.getAllNonDerivedContents(root).forEachRemaining(node -> {
                if (node instanceof XAbstractFeatureCall call) {
                    calls.add(call);
                }
            });
            String name = args[i + 1];
            calls.removeIf(call -> !call.getConcreteSyntaxFeatureName().equals(name));
            if (calls.size() != 1) {
                throw new IllegalArgumentException("Expected a single authored call of " + name);
            }
            var call = calls.getFirst();
            expectUnlinked(call);
            var linked = read(call, false);
            var first = call.getImplicitFirstArgument();
            var receiver = call.getImplicitReceiver();
            resource.relink();
            expectUnlinked(call);
            if ((first != null && first.eContainer() != null)
                    || (receiver != null && receiver.eContainer() != null)
                    || !linked.equals(read(call, true))
                    || (first != null && call.getImplicitFirstArgument() == first)
                    || (receiver != null && call.getImplicitReceiver() == receiver)) {
                throw new IllegalStateException("Relinking must reproduce fresh implicit containment");
            }
            System.out.println(call.eClass().getName() + "\t" + linked);
        }
    }
}
