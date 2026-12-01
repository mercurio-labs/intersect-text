package org.eclipse.xtext.example.domainmodel.jvmmodel;

import com.google.inject.Inject;
import org.eclipse.emf.ecore.EObject;
import org.eclipse.xtext.EcoreUtil2;
import org.eclipse.xtext.example.domainmodel.domainmodel.Entity;
import org.eclipse.xtext.example.domainmodel.domainmodel.Operation;
import org.eclipse.xtext.xbase.jvmmodel.IJvmDeclaredTypeAcceptor;
import org.eclipse.xtext.xbase.jvmmodel.IJvmModelInferrer;
import org.eclipse.xtext.xbase.jvmmodel.JvmTypesBuilder;

/** Supplies the JVM body associations required by the standalone link oracle. */
public final class DomainmodelJvmModelInferrer implements IJvmModelInferrer {
    @Inject private JvmTypesBuilder types;

    @Override
    public void infer(EObject root, IJvmDeclaredTypeAcceptor acceptor, boolean preIndexing) {
        for (var entity : EcoreUtil2.getAllContentsOfType(root, Entity.class)) {
            acceptor.accept(types.toClass(entity, entity.getName()), type -> {
                for (var feature : entity.getFeatures()) {
                    if (feature instanceof Operation operation) {
                        type.getMembers().add(types.toMethod(operation, operation.getName(),
                            operation.getType(), method -> types.setBody(method, operation.getBody())));
                    }
                }
            });
        }
    }
}
