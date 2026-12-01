import org.eclipse.emf.ecore.EcoreFactory;
import org.eclipse.emf.ecore.EcorePackage;

final class EObjectOperationTypes {
    public static void main(String[] args) {
        var factory = EcoreFactory.eINSTANCE;
        var pkg = factory.createEPackage();
        pkg.setName("user");
        pkg.setNsPrefix("user");
        pkg.setNsURI("urn:eobject-operations");
        var owner = factory.createEClass();
        owner.setName("Owner");
        pkg.getEClassifiers().add(owner);
        var top = EcorePackage.Literals.EOBJECT;

        var echo = factory.createEOperation();
        echo.setName("echo");
        echo.setEType(top);
        owner.getEOperations().add(echo);
        var value = factory.createEParameter();
        value.setName("value");
        value.setEType(top);
        echo.getEParameters().add(value);

        if (echo.getEType() != top || value.getEType() != top
                || !top.isInstance(pkg.getEFactoryInstance().create(owner))
                || owner.getEAllOperations().size() != 1) {
            throw new IllegalStateException("Unexpected EObject signature or inherited operations");
        }
        System.out.println("EObject types the input and result without adding reflection operations to Owner.");
    }
}
