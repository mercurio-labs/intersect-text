import java.util.Objects;
import java.util.List;
import java.io.NotSerializableException;
import org.eclipse.emf.ecore.EClassifier;
import org.eclipse.emf.ecore.EcoreFactory;
import org.eclipse.emf.ecore.EcorePackage;
import org.eclipse.emf.ecore.EStructuralFeature;

final class StructuralFeatureDefaults {
    public static void main(String[] args) {
        var factory = EcoreFactory.eINSTANCE;
        var attribute = factory.createEAttribute();
        check("primitive", attribute, EcorePackage.Literals.EINT, 1, null, 0);
        check("boxed", attribute, EcorePackage.Literals.EINTEGER_OBJECT, 1, null, null);
        check("explicit", attribute, EcorePackage.Literals.EINT, 1, "42", 42);
        checkObjectEncoding(attribute, "ACED0005737200116A6176612E6C616E672E496E746567657212E2A0A4F781873802000149000576616C7565787200106A6176612E6C616E672E4E756D62657286AC951D0B94E08B02000078700000002A");
        check("invalid", attribute, EcorePackage.Literals.EINT, 1, "invalid", null);
        check("many implicit", attribute, EcorePackage.Literals.EINT, -1, null, null);
        check("many explicit", attribute, EcorePackage.Literals.EINT, -1, "42", 42);
        check("empty string", attribute, EcorePackage.Literals.ESTRING, 1, "", "");
        check("string", attribute, EcorePackage.Literals.ESTRING, 1, "42", "42");
        checkObjectEncoding(attribute, "ACED00057400023432");
        check("zero upper", attribute, EcorePackage.Literals.EINT, 0, null, 0);
        check("no type", attribute, null, 1, "42", null);

        var generic = factory.createEGenericType();
        generic.setEClassifier(EcorePackage.Literals.EINT);
        attribute.setEGenericType(generic);
        checkDefault("generic many explicit", attribute, EcorePackage.Literals.EINT, -1, "42", 42);

        var reference = factory.createEReference();
        reference.setEType(EcorePackage.Literals.EOBJECT);
        checkDefault("class reference", reference, EcorePackage.Literals.EOBJECT, 1, null, null);

        var pkg = factory.createEPackage();
        pkg.setName("sample");
        pkg.setNsURI("urn:sample");
        pkg.setNsPrefix("sample");
        var mode = factory.createEEnum();
        mode.setName("Mode");
        pkg.getEClassifiers().add(mode);
        var first = factory.createEEnumLiteral();
        first.setName("FIRST");
        first.setLiteral("first");
        first.setValue(7);
        mode.getELiterals().add(first);
        var second = factory.createEEnumLiteral();
        second.setName("SECOND");
        second.setLiteral("second");
        mode.getELiterals().add(second);
        check("enum", attribute, mode, 1, null, first.getInstance());
        check("enum explicit", attribute, mode, 1, "second", second.getInstance());
        try {
            factory.convertToString(EcorePackage.Literals.EJAVA_OBJECT, attribute.getDefaultValue());
            throw new IllegalStateException("Dynamic enum default unexpectedly serialized as EJavaObject");
        } catch (RuntimeException error) {
            if (!(error.getCause() instanceof NotSerializableException)) {
                throw error;
            }
            System.out.println("enum explicit\tEJavaObject serialization rejected");
        }
        check("enum invalid", attribute, mode, 1, "FIRST", null);
        checkClassifierDefaults(mode);
        checkFeatureTypes(mode);
        checkClassMembership();
        checkGenericAncestry();
        checkInstanceClasses();
    }

    private static void checkInstanceClasses() {
        var classifier = EcoreFactory.eINSTANCE.createEClass();
        require(classifier.getInstanceClass() == null, "undeclared instance class");
        for (var sample : List.of(
                List.of("int", "int"), List.of("java.lang.String", "java.lang.String"),
                List.of("int[][]", "[[I"), List.of("[[I", "[[I"),
                List.of("java.lang.String[]", "[Ljava.lang.String;"))) {
            classifier.setInstanceClassName(sample.get(0));
            require(classifier.getInstanceClass().getName().equals(sample.get(1)), "instance class " + sample);
        }
        for (var name : List.of("void", "example.missing.Class", "example.missing.Class[]")) {
            classifier.setInstanceClassName(name);
            require(classifier.getInstanceClass() == null, "unresolved instance class " + name);
        }
        classifier.setInstanceTypeName("java.lang.Class<java.lang.String>[]");
        require(classifier.getInstanceClass().getName().equals("[Ljava.lang.Class;"), "parameterized instance type");
        classifier.setInstanceTypeName("T[]");
        require(classifier.getInstanceClass().getName().equals("[Ljava.lang.Object;"), "instance type variable");
        System.out.println("classifier instance classes verified");
    }

    private static void checkGenericAncestry() {
        var factory = EcoreFactory.eINSTANCE;
        var root = factory.createEClass();
        var left = factory.createEClass();
        var right = factory.createEClass();
        var leaf = factory.createEClass();
        var text = factory.createEClass();
        var other = factory.createEClass();
        root.getETypeParameters().add(factory.createETypeParameter());
        var leftParameter = factory.createETypeParameter();
        var rightParameter = factory.createETypeParameter();
        left.getETypeParameters().add(leftParameter);
        right.getETypeParameters().add(rightParameter);
        var leftArgument = factory.createEGenericType();
        leftArgument.setETypeParameter(leftParameter);
        var rightArgument = factory.createEGenericType();
        rightArgument.setETypeParameter(rightParameter);
        var leftRoot = application(root, leftArgument);
        var rightRoot = application(root, rightArgument);
        left.getEGenericSuperTypes().add(leftRoot);
        right.getEGenericSuperTypes().add(rightRoot);
        var leafLeft = application(left, application(text));
        var leafRight = application(right, application(text));
        leaf.getEGenericSuperTypes().addAll(List.of(leafLeft, leafRight));
        require(leaf.getEAllGenericSuperTypes().equals(List.of(leftRoot, leafLeft, leafRight)), "equivalent generic ancestors in a diamond");
        require(leftRoot.getETypeArguments().get(0).getETypeParameter() == leftParameter, "original ancestor argument");
        var otherRight = application(right, application(other));
        leaf.getEGenericSuperTypes().set(1, otherRight);
        require(leaf.getEAllGenericSuperTypes().equals(List.of(leftRoot, leafLeft, rightRoot, otherRight)), "distinct generic ancestors in a diamond");
        var rawRoot = application(root);
        leaf.getEGenericSuperTypes().add(1, rawRoot);
        require(leaf.getEAllGenericSuperTypes().equals(List.of(leftRoot, leafLeft, otherRight)), "raw ancestor between distinct applications");
        leaf.getEGenericSuperTypes().clear();
        leaf.getEGenericSuperTypes().addAll(List.of(rawRoot, leafLeft));
        require(leaf.getEAllGenericSuperTypes().equals(List.of(rawRoot, leafLeft)), "raw and applied ancestors");
        System.out.println("generic ancestry verified");
    }

    private static org.eclipse.emf.ecore.EGenericType application(EClassifier classifier,
            org.eclipse.emf.ecore.EGenericType... arguments) {
        var result = EcoreFactory.eINSTANCE.createEGenericType();
        result.setEClassifier(classifier);
        result.getETypeArguments().addAll(List.of(arguments));
        return result;
    }

    private static void checkClassMembership() {
        var factory = EcoreFactory.eINSTANCE;
        var base = factory.createEClass();
        var left = factory.createEClass();
        var right = factory.createEClass();
        var leaf = factory.createEClass();
        left.getESuperTypes().add(base);
        var generic = factory.createEGenericType();
        generic.setEClassifier(base);
        right.getEGenericSuperTypes().add(generic);
        leaf.getESuperTypes().addAll(List.of(left, right));
        var baseId = factory.createEAttribute();
        var leftName = factory.createEAttribute();
        var leafId = factory.createEAttribute();
        var baseLink = factory.createEReference();
        var rightChild = factory.createEReference();
        var leafLink = factory.createEReference();
        var baseOperation = factory.createEOperation();
        var leafOperation = factory.createEOperation();
        base.getEStructuralFeatures().addAll(List.of(baseId, baseLink));
        left.getEStructuralFeatures().add(leftName);
        right.getEStructuralFeatures().add(rightChild);
        leaf.getEStructuralFeatures().addAll(List.of(leafLink, leafId));
        base.getEOperations().add(baseOperation);
        leaf.getEOperations().add(leafOperation);
        baseId.setName("same-name");
        leafId.setName("same-name");
        baseId.setID(true);
        leafId.setID(true);
        rightChild.setContainment(true);
        rightChild.setDerived(true);
        require(leaf.getEAllAttributes().equals(List.of(baseId, leftName, leafId)), "inherited attributes");
        require(leaf.getEAllReferences().equals(List.of(baseLink, rightChild, leafLink)), "inherited references");
        require(leaf.getEAttributes().equals(List.of(leafId)), "local attributes");
        require(leaf.getEReferences().equals(List.of(leafLink)), "local references");
        require(leaf.getEAllContainments().equals(List.of(rightChild)), "inherited containments");
        require(leaf.getEAllOperations().equals(List.of(baseOperation, leafOperation)), "inherited operations");
        require(leaf.getEAllStructuralFeatures().equals(List.of(baseId, baseLink, leftName, rightChild, leafLink, leafId)), "inherited structural features");
        require(leaf.getEAllSuperTypes().equals(List.of(base, left, right)), "inherited super types");
        require(leaf.getEIDAttribute() == baseId, "inherited ID attribute");
        leaf.getESuperTypes().move(0, 1);
        require(leaf.getEAllSuperTypes().equals(List.of(base, right, left)), "reordered super types");
        require(leaf.getEAllStructuralFeatures().equals(List.of(baseId, baseLink, rightChild, leftName, leafLink, leafId)), "features after super type reorder");
        baseId.setID(false);
        leaf.getESuperTypes().move(0, 1);
        require(leaf.getEIDAttribute() == leafId, "local ID attribute after superclass edit");
        leafId.setID(false);
        leaf.getESuperTypes().move(0, 1);
        require(leaf.getEIDAttribute() == null, "absent ID attribute after superclass edit");
        System.out.println("class membership verified");
    }

    private static void checkClassifierDefaults(org.eclipse.emf.ecore.EEnum mode) {
        var factory = EcoreFactory.eINSTANCE;
        require(factory.createEClass().getDefaultValue() == null, "class default");
        require(factory.createEEnum().getDefaultValue() == null, "empty enum default");
        require(Objects.equals(EcorePackage.Literals.EINT.getDefaultValue(), 0), "intrinsic integer default");
        require(EcorePackage.Literals.EINTEGER_OBJECT.getDefaultValue() == null, "boxed classifier default");
        require(EcorePackage.Literals.ESTRING.getDefaultValue() == null, "string classifier default");
        require(EcorePackage.Literals.EJAVA_OBJECT.getDefaultValue() == null, "object classifier default");
        var nominal = factory.createEDataType();
        nominal.setName("EInt");
        nominal.setInstanceClassName("long");
        require(Objects.equals(nominal.getDefaultValue(), 0L), "nominal long default");
        var first = mode.getELiterals().get(0);
        var second = mode.getELiterals().get(1);
        require(mode.getDefaultValue() == first.getInstance(), "first enum default");
        mode.getELiterals().move(0, 1);
        require(mode.getDefaultValue() == second.getInstance(), "reordered enum default");
        mode.getELiterals().move(0, 1);
        System.out.println("classifier defaults verified");
    }

    private static void checkFeatureTypes(EClassifier mode) {
        var factory = EcoreFactory.eINSTANCE;
        var attribute = factory.createEAttribute();
        var reference = factory.createEReference();
        var opposite = factory.createEReference();
        var owner = factory.createEClass();
        var other = factory.createEClass();
        require(attribute.getEAttributeType() == null, "absent attribute type");
        require(reference.getEReferenceType() == null, "absent reference type");
        attribute.setEType(EcorePackage.Literals.EINT);
        require(attribute.getEAttributeType() == EcorePackage.Literals.EINT, "direct datatype");
        attribute.setEType(mode);
        require(attribute.getEAttributeType() == mode, "enum datatype");
        attribute.setEType(owner);
        require(attribute.getEAttributeType() == null, "class used as datatype");
        reference.setEType(owner);
        require(reference.getEReferenceType() == owner, "direct reference class");
        reference.setEType(EcorePackage.Literals.EINT);
        require(reference.getEReferenceType() == null, "datatype used as class");
        var generic = factory.createEGenericType();
        generic.setEClassifier(other);
        reference.setEGenericType(generic);
        require(reference.getEReferenceType() == other, "generic reference class");
        require(!reference.isContainer(), "no opposite");
        reference.setEOpposite(opposite);
        require(!reference.isContainer(), "non-containment opposite");
        opposite.setContainment(true);
        require(reference.isContainer(), "containment opposite");
        require(!attribute.isMany() && !attribute.isRequired(), "default multiplicities");
        for (int upper : new int[] {-2, -1, 0, 1, 2}) {
            attribute.setUpperBound(upper);
            require(attribute.isMany() == (upper == -1 || upper == 2), "upper bound " + upper);
        }
        for (int lower : new int[] {-1, 0, 1}) {
            attribute.setLowerBound(lower);
            require(attribute.isRequired() == (lower == 1), "lower bound " + lower);
        }
        System.out.println("feature types, containment and multiplicity verified");
    }

    private static void require(boolean condition, String label) {
        if (!condition) {
            throw new IllegalStateException("Incorrect " + label);
        }
    }

    private static void check(String label, EStructuralFeature attribute,
            EClassifier type, int upper, String literal, Object expected) {
        attribute.setEType(type);
        checkDefault(label, attribute, type, upper, literal, expected);
    }

    private static void checkDefault(String label, EStructuralFeature attribute,
            EClassifier type, int upper, String literal, Object expected) {
        if (attribute.getEType() != type) {
            throw new IllegalStateException(label + " resolved the wrong classifier");
        }
        attribute.setUpperBound(upper);
        attribute.setDefaultValueLiteral(literal);
        var actual = attribute.getDefaultValue();
        if (!Objects.equals(actual, expected)) {
            throw new IllegalStateException(label + " expected " + expected + " but was " + actual);
        }
        System.out.printf("%s\t%s%n", label, actual);
    }

    private static void checkObjectEncoding(EStructuralFeature attribute, String expected) {
        var actual = EcoreFactory.eINSTANCE.convertToString(EcorePackage.Literals.EJAVA_OBJECT,
                attribute.getDefaultValue());
        if (!expected.equals(actual)) {
            throw new IllegalStateException("Wrong EJavaObject encoding " + actual);
        }
    }
}
