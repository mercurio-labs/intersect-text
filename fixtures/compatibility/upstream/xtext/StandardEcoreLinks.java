import java.nio.file.Path;
import org.eclipse.emf.common.util.URI;
import org.eclipse.emf.ecore.EClass;
import org.eclipse.emf.ecore.EPackage;
import org.eclipse.emf.ecore.resource.impl.ResourceSetImpl;
import org.eclipse.emf.ecore.util.EcoreUtil;
import org.eclipse.emf.ecore.xmi.impl.EcoreResourceFactoryImpl;

final class StandardEcoreLinks {
    public static void main(String[] args) {
        var resources = new ResourceSetImpl();
        resources.getResourceFactoryRegistry().getExtensionToFactoryMap()
            .put("ecore", new EcoreResourceFactoryImpl());
        var standard = URI.createFileURI(Path.of(args[0]).toAbsolutePath().toString());
        var xtext = URI.createFileURI(Path.of(args[1]).toAbsolutePath().toString());
        resources.getURIConverter().getURIMap().put(
            URI.createURI("platform:/resource/org.eclipse.emf.ecore/model/Ecore.ecore"), standard);
        var standardResource = resources.getResource(standard, true);
        var xtextResource = resources.getResource(xtext, true);
        EcoreUtil.resolveAll(resources);
        if (!standardResource.getErrors().isEmpty() || !xtextResource.getErrors().isEmpty()) {
            throw new IllegalStateException("Could not load the pinned Ecore resources");
        }
        var standardPackage = (EPackage) standardResource.getContents().getFirst();
        var xtextPackage = (EPackage) xtextResource.getContents().getFirst();
        check(xtextPackage, standardPackage, "AbstractMetamodelDeclaration", "ePackage", "EPackage");
        check(xtextPackage, standardPackage, "TypeRef", "classifier", "EClassifier");
        check(xtextPackage, standardPackage, "EnumLiteralDeclaration", "enumLiteral", "EEnumLiteral");
    }

    private static void check(EPackage xtext, EPackage standard, String owner, String member, String target) {
        var declaration = (EClass) xtext.getEClassifier(owner);
        var resolved = declaration.getEStructuralFeature(member).getEType();
        if (resolved != standard.getEClassifier(target)) {
            throw new IllegalStateException(owner + "." + member + " did not select " + target);
        }
        System.out.printf("%s.%s -> %s#//%s%n", owner, member, standard.getNsURI(), target);
    }
}
