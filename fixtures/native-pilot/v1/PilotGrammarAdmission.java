import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.eclipse.emf.common.util.URI;
import org.eclipse.emf.ecore.EPackage;
import org.eclipse.emf.ecore.EcorePackage;
import org.eclipse.emf.ecore.resource.Resource;
import org.eclipse.emf.ecore.util.EcoreUtil;
import org.eclipse.emf.ecore.xmi.impl.EcoreResourceFactoryImpl;
import org.eclipse.xtext.Grammar;
import org.eclipse.xtext.XtextStandaloneSetup;
import org.eclipse.xtext.diagnostics.Severity;
import org.eclipse.xtext.resource.XtextResourceSet;
import org.eclipse.xtext.util.CancelIndicator;
import org.eclipse.xtext.validation.CheckMode;
import org.eclipse.xtext.validation.IResourceValidator;

/** Verifies admission of the original Pilot sources with the pinned Xtext validator. */
class PilotGrammarAdmission {
    public static void main(String[] args) throws Exception {
        if (args.length != 1) {
            throw new IllegalArgumentException("Usage: PilotGrammarAdmission PILOT_ROOT");
        }
        var root = Path.of(args[0]);
        var injector = new XtextStandaloneSetup().createInjectorAndDoEMFRegistration();
        var resources = injector.getInstance(XtextResourceSet.class);
        resources.getResourceFactoryRegistry().getExtensionToFactoryMap()
            .put("ecore", new EcoreResourceFactoryImpl());
        resources.getPackageRegistry().put(EcorePackage.eNS_URI, EcorePackage.eINSTANCE);
        var schemaPath = root.resolve("org.omg.sysml/model/SysML.ecore").toAbsolutePath();
        var schema = resources.getResource(URI.createFileURI(schemaPath.toString()), true);
        if (!schema.getErrors().isEmpty()) {
            throw new IllegalStateException(schema.getErrors().toString());
        }
        var pkg = (EPackage) schema.getContents().getFirst();
        resources.getPackageRegistry().put(pkg.getNsURI(), pkg);

        var grammars = new ArrayList<Resource>();
        for (var source : List.of(
                "org.omg.kerml.expressions.xtext/src/org/omg/kerml/expressions/xtext/KerMLExpressions.xtext",
                "org.omg.kerml.xtext/src/org/omg/kerml/xtext/KerML.xtext",
                "org.omg.sysml.xtext/src/org/omg/sysml/xtext/SysML.xtext")) {
            var qualifiedPath = source.split("/src/", 2)[1];
            var grammar = resources.createResource(URI.createURI("memory:/" + qualifiedPath));
            try (var input = Files.newInputStream(root.resolve(source))) {
                grammar.load(input, Map.of());
            }
            grammars.add(grammar);
        }
        EcoreUtil.resolveAll(resources);
        var parent = grammars.getFirst().getContents().getFirst();
        for (var resource : grammars.subList(1, grammars.size())) {
            if (!resource.getContents().isEmpty()
                    && !((Grammar) resource.getContents().getFirst()).getUsedGrammars().equals(List.of(parent))) {
                throw new IllegalStateException("Unexpected parent grammar in " + resource.getURI());
            }
        }
        var validator = injector.getInstance(IResourceValidator.class);
        boolean failed = false;
        for (var resource : grammars) {
            var errors = validator.validate(resource, CheckMode.ALL, CancelIndicator.NullImpl)
                .stream().filter(issue -> issue.getSeverity() == Severity.ERROR).toList();
            var name = resource.getContents().isEmpty() ? resource.getURI().toString()
                : ((Grammar) resource.getContents().getFirst()).getName();
            System.out.println(name + " resourceErrors=" + resource.getErrors().size()
                + " validationErrors=" + errors.size());
            resource.getErrors().forEach(System.err::println);
            errors.forEach(System.err::println);
            failed |= !resource.getErrors().isEmpty() || !errors.isEmpty();
        }
        if (failed) {
            throw new IllegalStateException("Pilot grammar validation failed");
        }
    }
}
