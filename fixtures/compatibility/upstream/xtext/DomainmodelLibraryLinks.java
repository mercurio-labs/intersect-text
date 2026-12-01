package intersect.oracle;

import static intersect.oracle.TerminalNegationOracle.fields;
import static intersect.oracle.TerminalNegationOracle.json;

import java.io.ByteArrayInputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Map;
import org.eclipse.emf.common.util.URI;
import org.eclipse.xtext.EcoreUtil2;
import org.eclipse.xtext.common.types.JvmFormalParameter;
import org.eclipse.xtext.common.types.JvmParameterizedTypeReference;
import org.eclipse.xtext.common.types.TypesPackage;
import org.eclipse.xtext.example.domainmodel.DomainmodelStandaloneSetup;
import org.eclipse.xtext.nodemodel.util.NodeModelUtils;
import org.eclipse.xtext.resource.XtextResource;
import org.eclipse.xtext.resource.XtextResourceSet;
import org.eclipse.xtext.xbase.XAbstractFeatureCall;
import org.eclipse.xtext.xbase.XbasePackage;
import org.eclipse.xtext.xtype.XImportDeclaration;
import org.eclipse.xtext.xtype.XtypePackage;

final class DomainmodelLibraryLinks {
    public static void main(String[] inputs) throws Exception {
        var injector = new DomainmodelStandaloneSetup().createInjectorAndDoEMFRegistration();
        boolean typesOnly = inputs.length > 0 && inputs[0].equals("--type-references");
        for (int index = typesOnly ? 1 : 0; index < inputs.length; index++) {
            String text = inputs[index];
            var resources = injector.getInstance(XtextResourceSet.class);
            var resource = (XtextResource) resources.createResource(URI.createURI("memory:/library.dmodel"));
            resource.load(new ByteArrayInputStream(text.getBytes(StandardCharsets.UTF_8)), Map.of());
            var parsed = resource.getParseResult();
            if (parsed.hasSyntaxErrors()) {
                throw new IllegalArgumentException("Invalid library-link fixture " + text);
            }
            var links = new ArrayList<Object>();
            var locals = new ArrayList<Object>();
            EcoreUtil2.getAllNonDerivedContents(parsed.getRootASTElement()).forEachRemaining(node -> {
                if (typesOnly && node instanceof JvmParameterizedTypeReference reference) {
                    var target = reference.getType();
                    var tokens = NodeModelUtils.findNodesForFeature(
                        reference, TypesPackage.eINSTANCE.getJvmParameterizedTypeReference_Type()
                    );
                    if (tokens.size() != 1) {
                        throw new IllegalStateException("Expected one type node");
                    }
                    var token = tokens.getFirst();
                    links.add(fields("start", token.getOffset(), "end", token.getEndOffset(),
                        "class", reference.eClass().getName(),
                        "target", target == null || target.eIsProxy() ? null : target.getIdentifier()));
                } else if (typesOnly && node instanceof XImportDeclaration declaration) {
                    var tokens = NodeModelUtils.findNodesForFeature(
                        declaration, XtypePackage.eINSTANCE.getXImportDeclaration_ImportedType()
                    );
                    if (tokens.isEmpty()) return;
                    if (tokens.size() != 1) throw new IllegalStateException("Expected one imported type node");
                    var token = tokens.getFirst();
                    var target = declaration.getImportedType();
                    links.add(fields("start", token.getOffset(), "end", token.getEndOffset(),
                        "class", declaration.eClass().getName(),
                        "target", target == null || target.eIsProxy() ? null : target.getIdentifier()));
                } else if (node instanceof XAbstractFeatureCall call) {
                    var target = call.getFeature();
                    if (typesOnly && !(target instanceof JvmFormalParameter)) return;
                    var tokens = NodeModelUtils.findNodesForFeature(
                        call, XbasePackage.eINSTANCE.getXAbstractFeatureCall_Feature()
                    );
                    if (tokens.size() != 1) {
                        throw new IllegalStateException("Expected one feature token");
                    }
                    var token = tokens.getFirst();
                    if (typesOnly && target instanceof JvmFormalParameter parameter) {
                        var declaration = NodeModelUtils.findActualNodeFor(parameter);
                        locals.add(fields("start", token.getOffset(), "end", token.getEndOffset(),
                            "name", parameter.getName(), "target_start", declaration.getOffset(),
                            "target_end", declaration.getEndOffset()));
                    } else {
                        links.add(fields("start", token.getOffset(), "end", token.getEndOffset(),
                            "class", call.eClass().getName(),
                            "target", target == null || target.eIsProxy() ? null : target.getIdentifier()));
                    }
                }
            });
            var row = fields("text", text, "links", links);
            if (typesOnly) row.put("locals", locals);
            System.out.println(json(row));
        }
    }
}
