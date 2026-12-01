package intersect.oracle;

import static intersect.oracle.TerminalNegationOracle.fields;
import static intersect.oracle.TerminalNegationOracle.json;

import java.io.StringReader;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.eclipse.emf.ecore.EObject;
import org.eclipse.xtext.example.domainmodel.DomainmodelStandaloneSetup;
import org.eclipse.xtext.linking.impl.LinkingHelper;
import org.eclipse.xtext.nodemodel.util.NodeModelUtils;
import org.eclipse.xtext.parser.IParser;

final class DomainmodelConstruction {
    private static Object project(EObject object) {
        if (object == null) {
            return null;
        }
        var type = object.eClass();
        var values = new LinkedHashMap<String, Object>();
        for (var attribute : type.getEAllAttributes()) {
            if (!attribute.isDerived() && !attribute.isTransient()) {
                values.put(attribute.getName(), object.eGet(attribute, false));
            }
        }
        for (var reference : type.getEAllContainments()) {
            if (reference.isDerived() || reference.isTransient()) {
                continue;
            }
            var value = object.eGet(reference, false);
            if (reference.isMany()) {
                var children = new ArrayList<Object>();
                for (Object child : (List<?>) value) {
                    children.add(project((EObject) child));
                }
                values.put(reference.getName(), children);
            } else {
                values.put(reference.getName(), project((EObject) value));
            }
        }
        return fields("class", type.getEPackage().getNsURI() + "#//" + type.getName(), "values", values);
    }

    private static List<Map<String, Object>> projectReferences(EObject root, LinkingHelper helper) {
        var references = new ArrayList<Map<String, Object>>();
        if (root != null) {
            var objects = new ArrayList<EObject>();
            objects.add(root);
            root.eAllContents().forEachRemaining(objects::add);
            for (var object : objects) {
                for (var reference : object.eClass().getEAllReferences()) {
                    if (reference.isContainment() || reference.isDerived() || reference.isTransient()) {
                        continue;
                    }
                    for (var node : NodeModelUtils.findNodesForFeature(object, reference)) {
                        int start = -1, end = -1;
                        for (var leaf : node.getLeafNodes()) {
                            if (!leaf.isHidden()) {
                                if (start == -1) start = leaf.getOffset();
                                end = leaf.getEndOffset();
                            }
                        }
                        if (start != -1) {
                            references.add(fields("start", start, "end", end,
                                "class", object.eClass().getName(), "field", reference.getName(),
                                "spelling", helper.getCrossRefNodeAsString(node, true)));
                        }
                    }
                }
            }
        }
        references.sort(Comparator.comparingInt(row -> (Integer) row.get("start")));
        return references;
    }

    public static void main(String[] inputs) {
        var injector = new DomainmodelStandaloneSetup().createInjectorAndDoEMFRegistration();
        var parser = injector.getInstance(IParser.class);
        boolean includeReferences = inputs.length > 0 && inputs[0].equals("--authored-references");
        var helper = includeReferences ? injector.getInstance(LinkingHelper.class) : null;
        for (int index = includeReferences ? 1 : 0; index < inputs.length; index++) {
            String text = inputs[index];
            var parsed = parser.parse(new StringReader(text));
            var diagnostics = new ArrayList<Object>();
            for (var issue : parsed.getSyntaxErrors()) {
                diagnostics.add(fields("start", issue.getOffset(), "end", issue.getEndOffset()));
            }
            var row = fields(
                "text", text,
                "syntax_ranges", diagnostics,
                "model", project(parsed.getRootASTElement())
            );
            if (includeReferences) row.put("references", projectReferences(parsed.getRootASTElement(), helper));
            System.out.println(json(row));
        }
    }
}
