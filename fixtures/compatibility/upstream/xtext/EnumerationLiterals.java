import org.eclipse.xtext.common.types.JvmEnumerationType;
import org.eclipse.xtext.common.types.JvmMember;
import org.eclipse.xtext.common.types.TypesFactory;

final class EnumerationLiterals {
    public static void main(String[] args) {
        var factory = TypesFactory.eINSTANCE;
        var enumeration = factory.createJvmEnumerationType();
        var field = factory.createJvmField();
        field.setSimpleName("metadata");
        var first = factory.createJvmEnumerationLiteral();
        first.setSimpleName("first");
        var second = factory.createJvmEnumerationLiteral();
        second.setSimpleName("second");
        print(enumeration);
        enumeration.getMembers().add(field);
        print(enumeration);
        enumeration.getMembers().add(second);
        enumeration.getMembers().add(first);
        print(enumeration);
        enumeration.getMembers().move(1, first);
        print(enumeration);
        enumeration.getMembers().remove(first);
        print(enumeration);
    }

    private static void print(JvmEnumerationType enumeration) {
        var members = String.join(",", enumeration.getMembers().stream().map(JvmMember::getSimpleName).toList());
        var literals = String.join(",", enumeration.getLiterals().stream().map(JvmMember::getSimpleName).toList());
        System.out.println(members + "|" + literals);
    }
}
