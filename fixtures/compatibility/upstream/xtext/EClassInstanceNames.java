import java.util.Map;
import org.eclipse.emf.ecore.EClass;
import org.eclipse.emf.ecore.EcoreFactory;
import org.eclipse.emf.ecore.EcorePackage;
import org.eclipse.emf.ecore.util.EcoreUtil;

final class EClassInstanceNames {
    public static void main(String[] args) {
        var factory = EcoreFactory.eINSTANCE;
        var pkg = factory.createEPackage();
        pkg.setName("test");
        pkg.setNsURI("urn:test");
        pkg.setNsPrefix("test");
        var entry = factory.createEClass();
        entry.setName("Entry");
        entry.setInstanceClassName(Map.Entry.class.getName());
        var other = factory.createEClass();
        other.setName("Other");
        other.setInstanceClassName(Map.Entry.class.getName());
        var derived = factory.createEClass();
        derived.setName("Derived");
        derived.setInstanceTypeName("example.Missing<java.lang.String>");
        derived.getESuperTypes().add(entry);
        pkg.getEClassifiers().add(entry);
        pkg.getEClassifiers().add(other);
        pkg.getEClassifiers().add(derived);

        for (String name : new String[] {"key", "value"}) {
            var feature = factory.createEAttribute();
            feature.setName(name);
            feature.setEType(EcorePackage.Literals.ESTRING);
            entry.getEStructuralFeatures().add(feature);
        }
        var object = EcoreUtil.create(derived);
        var key = derived.getEStructuralFeature("key");
        object.eSet(key, "alpha");
        if (object.eClass() != derived || key.getEContainingClass() != entry
                || other.getEStructuralFeature("key") != null
                || !"alpha".equals(object.eGet(key))) {
            throw new IllegalStateException("Host name changed the declarative object graph");
        }
        var ecoreEntry = (EClass) EcorePackage.eINSTANCE.getEClassifier("EStringToStringMapEntry");
        if (!(EcoreUtil.create(ecoreEntry) instanceof Map.Entry)) {
            throw new IllegalStateException("Expected the standard Ecore Java map adapter");
        }
        System.out.println("The declared class and inherited key are preserved. The standard entry has a Java map adapter.");
    }
}
