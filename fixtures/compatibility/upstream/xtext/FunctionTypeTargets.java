import org.eclipse.emf.common.util.URI;
import org.eclipse.emf.ecore.InternalEObject;
import org.eclipse.xtext.common.types.JvmType;
import org.eclipse.xtext.common.types.TypesFactory;
import org.eclipse.xtext.xtype.XtypeFactory;

final class FunctionTypeTargets {
    public static void main(String[] args) {
        var types = TypesFactory.eINSTANCE;
        for (String state : new String[] {"absent", "void", "boxed-void", "primitive", "unbound", "unresolved"}) {
            for (int arity : new int[] {0, 1, 5, 6, 7, 9}) {
                var function = XtypeFactory.eINSTANCE.createXFunctionTypeRef();
                for (int i = 0; i < arity; i++) {
                    function.getParamTypes().add(types.createJvmParameterizedTypeReference());
                }
                if (!state.equals("absent")) {
                    var returns = types.createJvmParameterizedTypeReference();
                    JvmType type = switch (state) {
                        case "void", "unresolved" -> types.createJvmVoid();
                        case "boxed-void" -> types.createJvmGenericType();
                        case "primitive" -> types.createJvmPrimitiveType();
                        default -> null;
                    };
                    if (state.equals("unresolved")) {
                        ((InternalEObject) type).eSetProxyURI(URI.createURI("java:/missing#void"));
                    } else if (state.equals("boxed-void")) {
                        ((org.eclipse.xtext.common.types.JvmGenericType) type).setSimpleName("Void");
                    }
                    returns.setType(type);
                    function.setReturnType(returns);
                }
                var target = (InternalEObject) function.getType();
                System.out.printf("%s\t%d\t%s%n", state, arity, target.eProxyURI());
            }
        }
    }
}
