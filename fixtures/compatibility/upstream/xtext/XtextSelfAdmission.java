import com.google.inject.Injector;
import java.io.ByteArrayInputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Comparator;
import java.util.HexFormat;
import java.util.IdentityHashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeSet;
import org.eclipse.emf.common.util.URI;
import org.eclipse.emf.ecore.EcorePackage;
import org.eclipse.emf.ecore.EClassifier;
import org.eclipse.emf.ecore.EEnumLiteral;
import org.eclipse.emf.ecore.EPackage;
import org.eclipse.emf.ecore.EObject;
import org.eclipse.emf.ecore.EReference;
import org.eclipse.emf.ecore.EStructuralFeature;
import org.eclipse.emf.ecore.util.EcoreUtil;
import org.eclipse.emf.ecore.xmi.impl.EcoreResourceFactoryImpl;
import org.eclipse.xtext.Action;
import org.eclipse.xtext.AbstractMetamodelDeclaration;
import org.eclipse.xtext.AbstractRule;
import org.eclipse.xtext.CharacterRange;
import org.eclipse.xtext.CrossReference;
import org.eclipse.xtext.GeneratedMetamodel;
import org.eclipse.xtext.Grammar;
import org.eclipse.xtext.Group;
import org.eclipse.xtext.Keyword;
import org.eclipse.xtext.ReferencedMetamodel;
import org.eclipse.xtext.XtextPackage;
import org.eclipse.xtext.XtextStandaloneSetup;
import org.eclipse.xtext.diagnostics.Severity;
import org.eclipse.xtext.parser.IParser;
import org.eclipse.xtext.nodemodel.util.NodeModelUtils;
import org.eclipse.xtext.resource.XtextResource;
import org.eclipse.xtext.resource.XtextResourceSet;
import org.eclipse.xtext.util.CancelIndicator;
import org.eclipse.xtext.validation.CheckMode;
import org.eclipse.xtext.validation.IResourceValidator;

final class XtextSelfAdmission {
    public static void main(String[] args) throws Exception {
        var injector = new XtextStandaloneSetup().createInjectorAndDoEMFRegistration();
        var resources = injector.getInstance(XtextResourceSet.class);
        for (var model : List.of(EcorePackage.eINSTANCE, XtextPackage.eINSTANCE)) {
            resources.getPackageRegistry().put(model.getNsURI(), model);
        }
        Grammar companion = null;
        if (args.length >= 4) {
            var terminalResource = resources.createResource(
                URI.createURI("classpath:/org/eclipse/xtext/common/Terminals.xtext"));
            try (var input = Files.newInputStream(Path.of(args[3]))) {
                terminalResource.load(input, Map.of());
            }
            require(terminalResource.getErrors().isEmpty(), "Common Terminals has syntax errors");
            require(terminalResource.getContents().size() == 1, "Common Terminals must have one root");
            companion = (Grammar) terminalResource.getContents().getFirst();
        }
        var resource = resources.createResource(URI.createURI("memory:/org/eclipse/xtext/Xtext.xtext"));
        try (var input = Files.newInputStream(Path.of(args[0]))) {
            resource.load(input, Map.of());
        }
        EcoreUtil.resolveAll(resources);
        var errors = injector.getInstance(IResourceValidator.class)
            .validate(resource, CheckMode.ALL, CancelIndicator.NullImpl).stream()
            .filter(issue -> issue.getSeverity() == Severity.ERROR).toList();
        if (!resource.getErrors().isEmpty() || !errors.isEmpty()) {
            throw new IllegalStateException(resource.getErrors() + " " + errors);
        }
        var grammar = (Grammar) resource.getContents().getFirst();
        for (var item : Map.of(
                "GeneratedMetamodel", EcorePackage.Literals.EPACKAGE,
                "ReferencedMetamodel", EcorePackage.Literals.EPACKAGE,
                "TypeRef", EcorePackage.Literals.ECLASSIFIER,
                "EnumLiteralDeclaration", EcorePackage.Literals.EENUM_LITERAL).entrySet()) {
            var rule = grammar.getRules().stream().filter(r -> r.getName().equals(item.getKey()))
                .findFirst().orElseThrow();
            var contents = rule.eAllContents();
            boolean found = false;
            while (contents.hasNext()) {
                if (contents.next() instanceof CrossReference reference
                        && reference.getType().getClassifier() == item.getValue()) {
                    found = true;
                    break;
                }
            }
            if (!found) {
                throw new IllegalStateException("Missing canonical Ecore cross-reference in " + item.getKey());
            }
        }
        System.out.println(grammar.getName() + " admitted with all four canonical Ecore cross-reference sites.");
        if (args.length >= 2) {
            compareConstruction(injector, Files.readString(Path.of(args[1])));
            try (var reader = Files.newBufferedReader(Path.of(args[0]))) {
                var parsed = injector.getInstance(IParser.class).parse(reader);
                require(!parsed.hasSyntaxErrors(), "Unchanged grammar has parser errors");
                projectContainment(parsed.getRootASTElement(), "/", "");
            }
            if (args.length >= 3 && args[2].equals("linked")) {
                projectLinkedGrammar(grammar, "");
                if (companion != null) {
                    require(grammar.getUsedGrammars().getFirst() == companion,
                        "Xtext should link to the explicitly selected Common Terminals source");
                    require(companion.eResource().getErrors().isEmpty(), "Common Terminals has link errors");
                    projectLinkedGrammar(companion, "terminal-");
                }
                var validator = injector.getInstance(IResourceValidator.class);
                if (args.length >= 5) {
                    projectAdditionalGrammar(resources, validator, companion, args[4], "statemachine-");
                }
                if (args.length >= 6) {
                    projectAdditionalGrammar(resources, validator, companion, args[5], "sitemap-");
                }
                if (args.length >= 7) {
                    projectAdditionalGrammar(resources, validator, null, args[6], "thing-");
                }
                if (args.length >= 8) {
                    projectAdditionalGrammar(resources, validator, null, args[7], "items-");
                }
                if (args.length >= 9) {
                    projectAdditionalGrammar(resources, validator, companion, args[8], "persistence-");
                }
                if (args.length >= 11) {
                    var uri = URI.createFileURI(Path.of(args[10]).toAbsolutePath().toString());
                    var imported = new EcoreResourceFactoryImpl().createResource(uri);
                    resources.getResources().add(imported);
                    imported.load(Map.of());
                    var pkg = (EPackage) imported.getContents().getFirst();
                    resources.getPackageRegistry().put(pkg.getNsURI(), pkg);
                    projectAdditionalGrammar(resources, validator, companion, args[9], "enum-scope-");
                }
                if (args.length >= 12) {
                    projectAdditionalGrammar(resources, validator, companion, args[11], "local-reference-");
                }
                if (args.length >= 13) {
                    projectAdditionalGrammar(resources, validator, companion, args[12], "shorthand-super-");
                }
                if (args.length >= 14) {
                    projectAdditionalGrammar(resources, validator, companion, args[13], "parameter-scope-");
                }
            }
        }
    }

    private static void projectAdditionalGrammar(XtextResourceSet resources, IResourceValidator validator,
            Grammar companion, String filename, String prefix) throws Exception {
        var path = Path.of(filename);
        var resource = resources.createResource(URI.createURI("memory:/" + path.getFileName()));
        try (var input = Files.newInputStream(path)) {
            resource.load(input, Map.of());
        }
        EcoreUtil.resolveAll(resource);
        var errors = validator.validate(resource, CheckMode.ALL, CancelIndicator.NullImpl).stream()
            .filter(issue -> issue.getSeverity() == Severity.ERROR).toList();
        require(errors.isEmpty(), path.getFileName() + " validation errors: " + errors);
        require(resource.getErrors().isEmpty(), path.getFileName() + " resource errors: " + resource.getErrors());
        require(resource.getContents().size() == 1, path.getFileName() + " must have one root");
        var grammar = (Grammar) resource.getContents().getFirst();
        var parents = grammar.getUsedGrammars();
        require(companion == null ? parents.isEmpty() : parents.equals(List.of(companion)),
            grammar.getName() + " linked to unexpected parent grammars");
        projectLinkedGrammar(grammar, prefix);
    }

    private static List<EStructuralFeature> storedFields(EObject object) {
        return object.eClass().getEAllStructuralFeatures().stream()
            .filter(field -> !field.isDerived() && !field.isTransient())
            .sorted(Comparator.comparing(EStructuralFeature::getName)).toList();
    }

    private static List<?> values(EObject object, EStructuralFeature field) {
        if (!object.eIsSet(field)) {
            return List.of();
        }
        var value = object.eGet(field);
        return field.isMany() ? (List<?>) value : List.of(value);
    }

    private static String containedPath(String path, String field, int index) {
        return (path.equals("/") ? path : path + "/") + field + "/" + index;
    }

    private static void indexPaths(EObject object, String path, Map<EObject, String> paths) {
        paths.put(object, path);
        for (var field : storedFields(object)) {
            if (field instanceof EReference ref && ref.isContainment()) {
                var children = values(object, field);
                for (int index = 0; index < children.size(); index++) {
                    indexPaths((EObject) children.get(index), containedPath(path, field.getName(), index), paths);
                }
            }
        }
    }

    /** Project resolved references using stable model identities. */
    private static void projectLinkedGrammar(Grammar grammar, String prefix) {
        projectContainment(grammar, "/", prefix + "linked-");
        var paths = new IdentityHashMap<EObject, String>();
        indexPaths(grammar, "/", paths);
        var references = new TreeSet<String>();
        projectReferences(grammar, paths, prefix, references);
        references.forEach(System.out::println);
    }

    private static void projectReferences(
            EObject object, Map<EObject, String> paths, String prefix, Set<String> rows) {
        for (var field : storedFields(object)) {
            if (!(field instanceof EReference ref)) {
                continue;
            }
            var targets = values(object, field);
            if (ref.isContainment()) {
                for (var target : targets) {
                    projectReferences((EObject) target, paths, prefix, rows);
                }
            } else {
                for (int index = 0; index < targets.size(); index++) {
                    var target = (EObject) targets.get(index);
                    var kind = NodeModelUtils.findNodesForFeature(object, field).isEmpty()
                        ? "implicit-reference" : "reference";
                    rows.add(String.format("%s%s\t%s\t%s\t%d\t%s", prefix, kind, paths.get(object),
                        field.getName(), index, referenceIdentity(target, paths)));
                }
            }
        }
    }

    private static String referenceIdentity(EObject target, Map<EObject, String> paths) {
        var local = paths.get(target);
        if (local != null) {
            return local;
        }
        if (target instanceof EPackage pkg) {
            return "package:" + pkg.getNsURI();
        }
        if (target instanceof EClassifier classifier) {
            return classifier.getEPackage().getNsURI() + "#//" + classifier.getName();
        }
        if (target instanceof EEnumLiteral literal) {
            var enumeration = literal.getEEnum();
            return referenceIdentity(enumeration, paths) + "/" + literal.getName();
        }
        if (target instanceof Grammar grammar) {
            return "grammar:" + grammar.getName();
        }
        if (target instanceof AbstractRule rule && rule.eContainer() instanceof Grammar grammar) {
            return "rule:" + grammar.getName() + "::" + rule.getName();
        }
        if (target instanceof AbstractMetamodelDeclaration declaration
                && declaration.eContainer() instanceof Grammar grammar) {
            return "metamodel:" + grammar.getName() + "::"
                + grammar.getMetamodelDeclarations().indexOf(declaration);
        }
        throw new IllegalStateException("Unexpected reference target " + target);
    }

    private static void projectContainment(EObject object, String path, String prefix) {
        System.out.printf("%sobject\t%s\t%s%n", prefix, path, object.eClass().getName());
        for (var field : storedFields(object)) {
            if (field instanceof EReference ref && !ref.isContainment()) {
                continue;
            }
            var values = values(object, field);
            for (int index = 0; index < values.size(); index++) {
                var entry = values.get(index);
                var name = field.getName();
                if (field instanceof EReference) {
                    projectContainment((EObject) entry, containedPath(path, name, index), prefix);
                } else {
                    var hex = HexFormat.of().formatHex(entry.toString().getBytes(StandardCharsets.UTF_8));
                    System.out.printf("%svalue\t%s\t%s\t%d\t%s%n", prefix, path, name, index, hex);
                }
            }
        }
    }

    private static void compareConstruction(Injector injector, String sample)
            throws Exception {
        var cases = new LinkedHashMap<String, String>();
        cases.put("range", sample);
        cases.put("keyword", sample.replace("'0'..'9'", "'0'"));
        cases.put("missing-end", sample.replace("'0'..'9'", "'0'.."));
        for (var item : cases.entrySet()) {
            var resources = injector.getInstance(XtextResourceSet.class);
            var resource = (XtextResource) resources.createResource(URI.createURI("memory:/demo/Tiny.xtext"));
            try (var input = new ByteArrayInputStream(item.getValue().getBytes(StandardCharsets.UTF_8))) {
                resource.load(input, Map.of());
            }
            if (item.getKey().equals("missing-end")) {
                require(resource.getParseResult().hasSyntaxErrors(), "Missing range endpoint was accepted");
                System.out.println("missing-end\trejected");
                continue;
            }
            require(!resource.getParseResult().hasSyntaxErrors(), "Sample has syntax errors");
            EcoreUtil.resolveAll(resources);
            var errors = injector.getInstance(IResourceValidator.class)
                .validate(resource, CheckMode.ALL, CancelIndicator.NullImpl).stream()
                .filter(issue -> issue.getSeverity() == Severity.ERROR).toList();
            require(errors.isEmpty(), "Invalid sample grammar " + errors);
            var grammar = (Grammar) resource.getContents().getFirst();
            var model = (GeneratedMetamodel) grammar.getMetamodelDeclarations().getFirst();
            require(model.getName().equals("tiny"), "Unexpected generated metamodel name");
            require(model.getEPackage().getNsURI().equals("urn:tiny"), "Unexpected generated package");
            var imported = (ReferencedMetamodel) grammar.getMetamodelDeclarations().get(1);
            require(imported.getEPackage() == EcorePackage.eINSTANCE, "Unexpected imported package");
            require(imported.getAlias().equals("ecore"), "Unexpected import alias");
            require(grammar.getRules().size() == 2, "Unexpected number of grammar rules");
            var parser = grammar.getRules().get(0);
            var terminal = grammar.getRules().get(1);
            var group = (Group) parser.getAlternatives();
            var action = (Action) group.getElements().get(0);
            var classifier = action.getType().getClassifier();
            require(classifier.getName().equals("Root") && classifier.getEPackage() == model.getEPackage(),
                "Unexpected action target");
            require(((Keyword) group.getElements().get(1)).getValue().equals("root"), "Unexpected parser keyword");
            var body = terminal.getAlternatives();
            String spelling = body instanceof CharacterRange range
                ? range.getLeft().getValue() + ".." + range.getRight().getValue()
                : ((Keyword) body).getValue();
            System.out.printf("%s\t%s\t%s\t%s\t%s\t%s%n", item.getKey(), grammar.getName(),
                parser.getName(), terminal.getName(), body.eClass().getName(), spelling);
            System.out.printf("links\t%s\t%s\t%s%n",
                model.getEPackage().getNsURI(), imported.getEPackage().getNsURI(), classifier.getName());
        }
    }

    private static void require(boolean condition, String message) {
        if (!condition) {
            throw new IllegalStateException(message);
        }
    }
}
