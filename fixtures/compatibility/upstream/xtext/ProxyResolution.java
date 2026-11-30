import org.eclipse.emf.common.util.URI;
import org.eclipse.emf.ecore.EObject;
import org.eclipse.emf.ecore.EcoreFactory;
import org.eclipse.emf.ecore.InternalEObject;
import org.eclipse.emf.ecore.resource.impl.ResourceImpl;
import org.eclipse.emf.ecore.resource.impl.ResourceSetImpl;
import org.eclipse.emf.ecore.util.EcoreUtil;

final class ProxyResolution {
    public static void main(String[] args) {
        var factory = EcoreFactory.eINSTANCE;
        var pkg = factory.createEPackage();
        pkg.setName("example");
        pkg.setNsPrefix("example");
        pkg.setNsURI("urn:example");
        var type = factory.createEClass();
        type.setName("Node");
        pkg.getEClassifiers().add(type);

        var explicit = factory.createEReference();
        explicit.setName("explicit");
        explicit.setEType(type);
        explicit.setResolveProxies(false);
        type.getEStructuralFeatures().add(explicit);
        var automatic = factory.createEReference();
        automatic.setName("automatic");
        automatic.setEType(type);
        type.getEStructuralFeatures().add(automatic);

        var resources = new ResourceSetImpl();
        var left = new ResourceImpl(URI.createURI("memory:/left"));
        var right = new ResourceImpl(URI.createURI("memory:/right"));
        resources.getResources().add(left);
        resources.getResources().add(right);
        var owner = EcoreUtil.create(type);
        var target = EcoreUtil.create(type);
        left.getContents().add(owner);
        right.getContents().add(target);
        var address = right.getURI().appendFragment(right.getURIFragment(target));
        owner.eSet(explicit, proxy(type, address));
        owner.eSet(automatic, proxy(type, address));

        var unresolved = (EObject) owner.eGet(explicit, true);
        if (!unresolved.eIsProxy() || owner.eGet(automatic, true) != target
                || EcoreUtil.resolve(unresolved, owner) != target) {
            throw new IllegalStateException("Unexpected proxy resolution");
        }
        System.out.println("Non-resolving read preserves its proxy. Automatic read and explicit resolution find the target.");
    }

    private static EObject proxy(org.eclipse.emf.ecore.EClass type, URI address) {
        var proxy = (InternalEObject) EcoreUtil.create(type);
        proxy.eSetProxyURI(address);
        return proxy;
    }
}
