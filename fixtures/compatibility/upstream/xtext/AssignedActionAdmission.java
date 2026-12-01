import java.io.ByteArrayInputStream;
import java.nio.charset.StandardCharsets;
import java.util.List;
import java.util.Map;
import org.eclipse.emf.common.util.URI;
import org.eclipse.emf.ecore.EClass;
import org.eclipse.emf.ecore.EPackage;
import org.eclipse.emf.ecore.EcoreFactory;
import org.eclipse.xtext.XtextStandaloneSetup;
import org.eclipse.xtext.diagnostics.Severity;
import org.eclipse.xtext.resource.XtextResourceSet;
import org.eclipse.xtext.util.CancelIndicator;
import org.eclipse.xtext.validation.CheckMode;
import org.eclipse.xtext.validation.IResourceValidator;

final class AssignedActionAdmission {
    private record Case(String body, boolean admitsWord) {}

    public static void main(String[] args) throws Exception {
        var injector = new XtextStandaloneSetup().createInjectorAndDoEMFRegistration();
        var factory = EcoreFactory.eINSTANCE;
        var model = factory.createEPackage();
        model.setName("tree");
        model.setNsPrefix("t");
        model.setNsURI("urn:assigned-action");
        var expr = type(model, "Expr");
        var word = type(model, "Word", expr);
        type(model, "Number", expr);
        var wrap = type(model, "Wrap", expr);
        var left = factory.createEReference();
        left.setName("left");
        left.setContainment(true);
        wrap.getEStructuralFeatures().add(left);

        for (var test : List.of(
                new Case("Word ({t::Wrap.left=current} '+')?", true),
                new Case("(Word | Number) {t::Wrap.left=current} '+'", false),
                new Case("Word ({t::Wrap.left=current} '+')*", false))) {
            for (var target : List.of(word, expr)) {
                left.setEType(target);
                var resources = injector.getInstance(XtextResourceSet.class);
                resources.createResource(URI.createURI("memory:/tree.ecore")).getContents().add(model);
                resources.getPackageRegistry().put(model.getNsURI(), model);
                String text = """
                    grammar example.Choice
                    import "urn:assigned-action" as t
                    Entry returns t::Expr: %s;
                    Word returns t::Word: {t::Word} 'word';
                    Number returns t::Number: {t::Number} 'number';
                    """.formatted(test.body());
                var resource = resources.createResource(URI.createURI("memory:/example/Choice.xtext"));
                resource.load(new ByteArrayInputStream(text.getBytes(StandardCharsets.UTF_8)), Map.of());
                var issues = injector.getInstance(IResourceValidator.class)
                    .validate(resource, CheckMode.ALL, CancelIndicator.NullImpl).stream()
                    .filter(issue -> issue.getSeverity() == Severity.ERROR).toList();
                boolean admitted = target == expr || test.admitsWord();
                if (admitted ? !issues.isEmpty()
                        : issues.size() != 1 || !issues.getFirst().getMessage().contains(
                            "Cannot find compatible feature left in sealed EClass Wrap")) {
                    throw new IllegalStateException(test.body() + " -> " + target.getName() + ": " + issues);
                }
                System.out.printf("%s -> %s admitted=%s%n", test.body(), target.getName(), admitted);
            }
        }
    }

    private static EClass type(EPackage pkg, String name, EClass... parents) {
        var type = EcoreFactory.eINSTANCE.createEClass();
        type.setName(name);
        type.getESuperTypes().addAll(List.of(parents));
        pkg.getEClassifiers().add(type);
        return type;
    }
}
