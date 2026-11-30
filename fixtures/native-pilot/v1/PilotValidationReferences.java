// Independent verification with the pinned Pilot runtime.
import com.google.gson.GsonBuilder;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import org.eclipse.emf.common.util.URI;
import org.eclipse.emf.ecore.EObject;
import org.eclipse.emf.ecore.EReference;
import org.eclipse.emf.ecore.util.EcoreUtil;
import org.eclipse.xtext.CrossReference;
import org.eclipse.xtext.linking.impl.DefaultLinkingService;
import org.eclipse.xtext.linking.lazy.LazyLinkingResource;
import org.eclipse.xtext.naming.IQualifiedNameConverter;
import org.eclipse.xtext.nodemodel.INode;
import org.eclipse.xtext.nodemodel.util.NodeModelUtils;
import org.eclipse.xtext.resource.XtextResourceSet;
import org.eclipse.xtext.util.CancelIndicator;
import org.eclipse.xtext.validation.CheckMode;
import org.omg.kerml.xtext.KerMLStandaloneSetup;
import org.omg.sysml.lang.sysml.Association;
import org.omg.sysml.lang.sysml.Element;
import org.omg.sysml.lang.sysml.SysMLPackage;
import org.omg.sysml.util.ElementUtil;
import org.omg.sysml.util.TypeUtil;
import org.omg.sysml.xtext.SysMLStandaloneSetup;

/** Observe held targets and fresh fragment lookups for two authored redefinitions. */
class PilotValidationReferences {
    private static final String OCCURRENCES =
        "Kernel Libraries/Kernel Semantic Library/Occurrences.kerml";

    record Occurrence(EObject owner, EReference feature, INode node, String spelling) {}
    record Reference(String owner, String feature, String spelling, int start, int end) {}
    record Address(String resource, String path, String kind) {}
    record Phase(List<Address> targets, List<String> resourceErrors) {}
    record Issue(String severity, String code, String message) {}
    record Observation(String file, List<Reference> references, Phase afterResolution,
                       List<Issue> validationIssues, Phase afterValidation,
                       Phase fragmentLookup, Phase afterFragmentLookup) {}
    record LookupObservation(String file, String phase, List<Reference> references,
                             Phase afterResolution, Phase fragmentLookup, Phase afterFragmentLookup) {}
    record ScopeLookup(String spelling, String heldDeclaredName, String heldEffectiveName,
                       Address scopeTarget, List<Address> linkingServiceTargets,
                       AssociationScope association) {}
    record AssociationScope(String name, boolean transformed, List<String> ownedGenerals,
                            List<String> implicitGenerals) {}
    record ScopeObservation(LookupObservation lifecycle, List<ScopeLookup> scope) {}

    private static List<Occurrence> occurrences(LazyLinkingResource resource, boolean pinned) {
        var occurrences = new ArrayList<Occurrence>();
        var objects = resource.getAllContents();
        while (objects.hasNext()) {
            var owner = objects.next();
            if (!(owner.eClass().getEStructuralFeature("redefinedFeature") instanceof EReference feature)) {
                continue;
            }
            for (var node : NodeModelUtils.findNodesForFeature(owner, feature)) {
                if (node.getGrammarElement() instanceof CrossReference
                        && (!pinned || node.getOffset() == 29339 || node.getOffset() == 29457)) {
                    occurrences.add(new Occurrence(owner, feature, node,
                        resource.getLinkingHelper().getCrossRefNodeAsString(node, true)));
                }
            }
        }
        occurrences.sort(Comparator.comparingInt(occurrence -> occurrence.node().getOffset()));
        if (pinned && !occurrences.stream().map(Occurrence::spelling).toList()
                .equals(List.of("source", "target"))) {
            throw new IllegalStateException("Pinned InsideOf redefinitions changed");
        }
        if (occurrences.isEmpty()) throw new IllegalStateException("No authored redefinitions");
        return occurrences;
    }

    private static String containmentPath(EObject object) {
        var root = object.eResource().getContents().getFirst();
        if (object == root) return "$";
        var relative = EcoreUtil.getRelativeURIFragmentPath(root, object);
        return "$/" + relative.replaceAll("@([^./]+)\\.(\\d+)", "$1/$2");
    }

    private static Address address(Path root, EObject object) {
        if (object == null || object.eIsProxy()) return null;
        var file = Path.of(object.eResource().getURI().toFileString());
        return new Address(resourceName(root, file),
            containmentPath(object), object.eClass().getName());
    }

    private static String resourceName(Path root, Path file) {
        return file.startsWith(root)
            ? "sysml.library/" + root.relativize(file).toString().replace(java.io.File.separatorChar, '/')
            : file.getFileName().toString();
    }

    private static Phase observe(Path root, LazyLinkingResource resource,
                                 List<Occurrence> occurrences, boolean lookup) {
        var targets = occurrences.stream().map(occurrence -> {
            var target = lookup
                ? resource.getEObject(resource.getEncoder().encode(
                    occurrence.owner(), occurrence.feature(), occurrence.node()))
                : (EObject) occurrence.owner().eGet(occurrence.feature(), false);
            return address(root, target);
        }).toList();
        return new Phase(targets, resource.getErrors().stream().map(error -> error.getMessage()).toList());
    }

    private static AssociationScope observeAssociation(EObject owner) {
        for (var element = owner; element != null; element = element.eContainer()) {
            if (!(element instanceof Association association)) continue;
            var owned = association.getOwnedSpecialization().stream()
                .map(specialization -> specialization.getGeneral())
                .filter(java.util.Objects::nonNull)
                .map(Element::getQualifiedName).toList();
            var implicit = TypeUtil.getImplicitGeneralTypesFor(association).stream()
                .map(Element::getQualifiedName).toList();
            return new AssociationScope(association.getQualifiedName(), ElementUtil.isTransformed(association),
                owned, implicit);
        }
        return null;
    }

    private static List<ScopeLookup> observeScope(Path root, LazyLinkingResource resource,
                                                  List<Occurrence> occurrences,
                                                  IQualifiedNameConverter names) {
        var service = (DefaultLinkingService) resource.getLinkingService();
        return occurrences.stream().map(occurrence -> {
            var held = (Element) occurrence.owner().eGet(occurrence.feature(), false);
            var scope = service.getScopeProvider().getScope(occurrence.owner(), occurrence.feature());
            var association = observeAssociation(occurrence.owner());
            var selected = scope.getSingleElement(names.toQualifiedName(occurrence.spelling()));
            var linked = service.getLinkedObjects(occurrence.owner(), occurrence.feature(), occurrence.node());
            return new ScopeLookup(occurrence.spelling(), held == null ? null : held.getDeclaredName(),
                held == null ? null : held.getName(),
                selected == null ? null : address(root, selected.getEObjectOrProxy()),
                linked.stream().map(target -> address(root, target)).toList(), association);
        }).toList();
    }

    public static void main(String[] args) throws Exception {
        if (args.length < 1 || args.length > 3) {
            throw new IllegalArgumentException(
                "Usage: PilotValidationReferences LIBRARY [validated|resolved|transformed|resolved-scope|transformed-scope] [CONTROL]");
        }
        var root = Path.of(args[0]).toAbsolutePath().normalize();
        var phase = args.length > 1 ? args[1] : "validated";
        boolean traceScope = phase.equals("resolved-scope") || phase.equals("transformed-scope");
        if (traceScope) phase = phase.substring(0, phase.length() - "-scope".length());
        if (!List.of("validated", "resolved", "transformed").contains(phase)) {
            throw new IllegalArgumentException("Unknown lookup phase: " + phase);
        }
        boolean pinned = args.length < 3;
        var input = pinned ? root.resolve(OCCURRENCES) : Path.of(args[2]).toAbsolutePath().normalize();
        var file = resourceName(root, input);
        var injector = new KerMLStandaloneSetup().createInjectorAndDoEMFRegistration();
        new SysMLStandaloneSetup().createInjectorAndDoEMFRegistration();
        var resources = injector.getInstance(XtextResourceSet.class);
        resources.getPackageRegistry().put(SysMLPackage.eNS_URI, SysMLPackage.eINSTANCE);
        try (var walk = Files.walk(root)) {
            for (var path : walk.filter(Files::isRegularFile)
                    .filter(candidate -> candidate.toString().endsWith(".kerml")
                        || candidate.toString().endsWith(".sysml"))
                    .sorted().toList()) {
                resources.getResource(URI.createFileURI(path.toString()), true);
            }
        }
        var resource = (LazyLinkingResource) resources.getResource(
            URI.createFileURI(input.toString()), !pinned);
        if (resource == null || resource.getParseResult().hasSyntaxErrors()) {
            throw new IllegalStateException("Cannot parse " + file);
        }
        EcoreUtil.resolveAll(resource);
        var occurrences = occurrences(resource, pinned);
        var references = occurrences.stream().map(occurrence -> new Reference(
            containmentPath(occurrence.owner()), occurrence.feature().getName(),
            occurrence.spelling(), occurrence.node().getOffset(), occurrence.node().getEndOffset())).toList();
        var afterResolution = observe(root, resource, occurrences, false);
        var gson = new GsonBuilder().serializeNulls().setPrettyPrinting().create();
        if (!phase.equals("validated")) {
            if (phase.equals("transformed")) ElementUtil.transformAll(resource, false);
            var scope = traceScope
                ? observeScope(root, resource, occurrences, injector.getInstance(IQualifiedNameConverter.class))
                : List.<ScopeLookup>of();
            var lookup = observe(root, resource, occurrences, true);
            var afterLookup = observe(root, resource, occurrences, false);
            var observation = new LookupObservation(
                file, phase, references, afterResolution, lookup, afterLookup);
            System.out.println(gson.toJson(traceScope ? new ScopeObservation(observation, scope) : observation));
            return;
        }
        var issues = resource.getResourceServiceProvider().getResourceValidator()
            .validate(resource, CheckMode.ALL, CancelIndicator.NullImpl).stream()
            .map(issue -> new Issue(issue.getSeverity().toString(), issue.getCode(), issue.getMessage())).toList();
        var afterValidation = observe(root, resource, occurrences, false);
        var lookup = observe(root, resource, occurrences, true);
        var afterLookup = observe(root, resource, occurrences, false);
        var observation = new Observation(file, references,
            afterResolution, issues, afterValidation, lookup, afterLookup);
        System.out.println(gson.toJson(observation));
    }
}
