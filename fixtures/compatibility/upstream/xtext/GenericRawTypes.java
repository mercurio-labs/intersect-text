import org.eclipse.emf.ecore.EClassifier;
import org.eclipse.emf.ecore.EGenericType;
import org.eclipse.emf.ecore.ETypeParameter;
import org.eclipse.emf.ecore.EcoreFactory;
import org.eclipse.emf.ecore.EcorePackage;

final class GenericRawTypes {
    private static final EcoreFactory FACTORY = EcorePackage.eINSTANCE.getEcoreFactory();

    private static EGenericType use(EClassifier classifier) {
        var type = FACTORY.createEGenericType();
        type.setEClassifier(classifier);
        return type;
    }

    private static void expect(String label, EGenericType type, EClassifier expected) {
        if (type.getERawType() != expected) {
            throw new IllegalStateException(label + " returned " + type.getERawType());
        }
    }

    private static void checkParameter(ETypeParameter parameter, EClassifier standalone,
            EClassifier classType, EClassifier datatype) {
        var detached = FACTORY.createEGenericType();
        detached.setETypeParameter(parameter);
        expect("standalone", detached, standalone);

        var referenceUse = FACTORY.createEGenericType();
        FACTORY.createEReference().setEGenericType(referenceUse);
        referenceUse.setETypeParameter(parameter);
        expect("reference", referenceUse, classType);

        var attributeUse = FACTORY.createEGenericType();
        FACTORY.createEAttribute().setEGenericType(attributeUse);
        attributeUse.setETypeParameter(parameter);
        expect("attribute", attributeUse, datatype);

        var superclassUse = FACTORY.createEGenericType();
        FACTORY.createEClass().getEGenericSuperTypes().add(superclassUse);
        superclassUse.setETypeParameter(parameter);
        expect("supertype", superclassUse, classType);
    }

    public static void main(String[] args) {
        var node = FACTORY.createEClass();
        var object = EcorePackage.Literals.EOBJECT;
        var javaObject = EcorePackage.Literals.EJAVA_OBJECT;
        var string = EcorePackage.Literals.ESTRING;

        var application = use(node);
        application.getETypeArguments().add(use(string));
        expect("application", application, node);
        var wildcard = FACTORY.createEGenericType();
        wildcard.setEUpperBound(use(node));
        expect("upper-bounded wildcard", wildcard, javaObject);
        wildcard.setEUpperBound(null);
        wildcard.setELowerBound(use(node));
        expect("lower-bounded wildcard", wildcard, javaObject);

        var parameter = FACTORY.createETypeParameter();
        parameter.getEBounds().add(use(string));
        parameter.getEBounds().add(use(node));
        checkParameter(parameter, string, node, string);
        parameter.getEBounds().move(0, 1);
        checkParameter(parameter, node, node, string);
        var alias = FACTORY.createETypeParameter();
        var parameterUse = FACTORY.createEGenericType();
        parameterUse.setETypeParameter(parameter);
        alias.getEBounds().add(parameterUse);
        checkParameter(alias, node, node, javaObject);
        checkParameter(FACTORY.createETypeParameter(), javaObject, object, javaObject);
        System.out.println("Pinned EMF raw classifier identities passed.");
    }
}
