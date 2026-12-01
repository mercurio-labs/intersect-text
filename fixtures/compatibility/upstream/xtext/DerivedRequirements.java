import java.util.TreeSet;
import org.eclipse.emf.ecore.EClass;
import org.eclipse.emf.ecore.EReference;
import org.eclipse.xtext.common.types.TypesPackage;
import org.eclipse.xtext.xbase.XbasePackage;
import org.eclipse.xtext.xtype.XtypePackage;

final class DerivedRequirements {
    public static void main(String[] args) {
        var rows = new TreeSet<String>();
        for (var pkg : new org.eclipse.emf.ecore.EPackage[] {
            TypesPackage.eINSTANCE, XtypePackage.eINSTANCE, XbasePackage.eINSTANCE
        }) {
            for (var classifier : pkg.getEClassifiers()) {
                if (!(classifier instanceof EClass owner)) continue;
                for (var feature : owner.getEStructuralFeatures()) {
                    if (!feature.isDerived()) continue;
                    rows.add(String.join("\t", pkg.getNsURI(), owner.getName(), feature.getName(),
                        Boolean.toString(feature instanceof EReference),
                        Boolean.toString(feature.isChangeable()),
                        Boolean.toString(feature.isTransient()),
                        Integer.toString(feature.getLowerBound()),
                        Integer.toString(feature.getUpperBound())));
                }
            }
        }
        rows.forEach(System.out::println);
    }
}
