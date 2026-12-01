import java.io.InputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import org.eclipse.emf.common.util.URI;
import org.eclipse.emf.ecore.util.EcoreUtil;
import org.eclipse.xtext.Grammar;
import org.eclipse.xtext.GrammarUtil;
import org.eclipse.xtext.XtextStandaloneSetup;
import org.eclipse.xtext.common.types.TypesPackage;
import org.eclipse.xtext.diagnostics.Severity;
import org.eclipse.xtext.resource.XtextResourceSet;
import org.eclipse.xtext.util.CancelIndicator;
import org.eclipse.xtext.validation.CheckMode;
import org.eclipse.xtext.validation.IResourceValidator;
import org.eclipse.xtext.xbase.XbasePackage;
import org.eclipse.xtext.xtype.XtypePackage;

final class DomainAdmission {
    public static void main(String[] args) throws Exception {
        var injector = new XtextStandaloneSetup().createInjectorAndDoEMFRegistration();
        var resources = injector.getInstance(XtextResourceSet.class);
        for (var model : List.of(TypesPackage.eINSTANCE, XtypePackage.eINSTANCE, XbasePackage.eINSTANCE)) {
            resources.getPackageRegistry().put(model.getNsURI(), model);
        }
        var domain = resources.createResource(URI.createURI(
            "memory:/org/eclipse/xtext/example/domainmodel/Domainmodel.xtext"));
        try (var stream = Files.newInputStream(Path.of(args[0]))) {
            domain.load(stream, Map.of());
        }
        for (String grammar : List.of("Xbase", "Xtype")) {
            var path = "/org/eclipse/xtext/xbase/" + grammar + ".xtext";
            try (InputStream stream = XbasePackage.class.getResourceAsStream(path)) {
                if (stream == null) {
                    throw new IllegalStateException("Missing published grammar " + path);
                }
                resources.createResource(URI.createURI("memory:" + path)).load(stream, Map.of());
            }
        }
        EcoreUtil.resolveAll(resources);
        var issues = injector.getInstance(IResourceValidator.class)
            .validate(domain, CheckMode.ALL, CancelIndicator.NullImpl);
        for (var issue : issues) {
            System.out.printf("%s %s%n", issue.getSeverity(), issue.getMessage());
        }
        var grammar = (Grammar) domain.getContents().get(0);
        int local = grammar.getRules().size();
        int inherited = GrammarUtil.allRules(grammar).size() - local;
        var validationErrors = issues.stream().filter(issue -> issue.getSeverity() == Severity.ERROR).count();
        System.out.printf("%s local=%d inherited=%d resourceErrors=%d validationErrors=%d%n",
            grammar.getName(), local, inherited, domain.getErrors().size(), validationErrors);
        if (!domain.getErrors().isEmpty() || validationErrors != 0 || local != 7 || inherited != 87) {
            throw new IllegalStateException("Unexpected Domainmodel grammar admission");
        }
    }
}
