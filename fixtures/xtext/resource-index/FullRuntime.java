package intersect.oracle;

import java.io.ByteArrayInputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Base64;
import java.util.List;
import java.util.Arrays;
import java.util.Map;
import java.util.HashMap;

import com.google.inject.AbstractModule;
import com.google.inject.Guice;
import com.google.inject.Module;
import com.google.inject.util.Modules;

import org.eclipse.emf.common.util.URI;
import org.eclipse.emf.ecore.EObject;
import org.eclipse.emf.ecore.EPackage;
import org.eclipse.xtext.ISetup;
import org.eclipse.xtext.resource.IContainer;
import org.eclipse.xtext.resource.XtextResourceSet;
import org.eclipse.xtext.resource.containers.IAllContainersState;
import org.eclipse.xtext.resource.containers.StateBasedContainerManager;

import static intersect.oracle.TerminalNegationOracle.fields;
import static intersect.oracle.TerminalNegationOracle.json;

public final class FullRuntime {
  private static final String OWNER_CLASS = "Feature";
  private static final String REFERENCE_FEATURE = "target";
  private static final boolean MANY_REFERENCES = false;
  // Each test resource occupies its own container. The header gives the
  // ordered visible container handles for each referring resource.
  private static com.google.inject.Injector workspaceInjector(String grammar, String header)
      throws Exception {
    Map<String, List<String>> visible = new HashMap<>();
    String[] rows = header.split(";", -1);
    for (int row = 0; row < rows.length; row++) {
      visible.put(Integer.toString(row), rows[row].isEmpty()
          ? List.of() : Arrays.asList(rows[row].split(",")));
    }
    var state = new IAllContainersState() {
      public boolean isEmpty(String handle) { return !visible.containsKey(handle); }
      public List<String> getVisibleContainerHandles(String handle) {
        return visible.getOrDefault(handle, List.of());
      }
      public List<URI> getContainedURIs(String handle) {
        return isEmpty(handle) ? List.of() : List.of(URI.createURI("memory:/" + handle + ".lexicaltest"));
      }
      public String getContainerHandle(URI uri) {
        String handle = uri.trimFileExtension().lastSegment();
        return visible.containsKey(handle) ? handle : null;
      }
    };
    org.eclipse.xtext.common.TerminalsStandaloneSetup.doSetup();
    var runtime = (Module) Class.forName(grammar + "RuntimeModule").getConstructor().newInstance();
    var injector = Guice.createInjector(Modules.override(runtime).with(new AbstractModule() {
      protected void configure() {
        bind(IContainer.Manager.class).to(StateBasedContainerManager.class);
        bind(IAllContainersState.Provider.class).toInstance(descriptions -> state);
      }
    }));
    var setup = (org.eclipse.xtext.ISetup) Class.forName(grammar + "StandaloneSetup").getConstructor().newInstance();
    setup.getClass().getMethod("register", com.google.inject.Injector.class).invoke(setup, injector);
    return injector;
  }
  private static Object feature(EObject object, String name) {
    var field = object.eClass().getEStructuralFeature(name);
    return field == null ? null : object.eGet(field);
  }

  private static Object targetIdentity(EObject target) {
    if (target == null || target.eIsProxy()) {
      return null;
    }
    var traversal = target.eResource().getAllContents();
    int ordinal = 0;
    while (traversal.hasNext() && traversal.next() != target) {
      ordinal++;
    }
    return fields("resource", target.eResource().getURI().toString(),
                  "name", feature(target, "name"), "class", target.eClass().getName(),
                  "ordinal", ordinal);
  }

  public static void main(String[] args) throws Exception {
    for (String name : args[0].split(",")) {
      var model = (EPackage) Class.forName(name).getField("eINSTANCE").get(null);
      EPackage.Registry.INSTANCE.put(model.getNsURI(), model);
    }
    var setup = (ISetup) Class.forName(args[1] + "StandaloneSetup").getConstructor().newInstance();
    var text = new String(Base64.getDecoder().decode(args[2]), StandardCharsets.UTF_8);
    int headerEnd = text.indexOf((char) 29);
    var injector = headerEnd < 0 ? setup.createInjectorAndDoEMFRegistration()
        : workspaceInjector(args[1], text.substring(0, headerEnd));
    var resources = injector.getInstance(XtextResourceSet.class);
    if (headerEnd >= 0) {
      text = text.substring(headerEnd + 1);
    }
    var sources = text.split(String.valueOf((char) 30), -1);
    for (int index = 0; index < sources.length; index++) {
      var resource = resources.createResource(URI.createURI("memory:/" + index + ".lexicaltest"));
      resource.load(new ByteArrayInputStream(sources[index].getBytes(StandardCharsets.UTF_8)), null);
      if (!resource.getErrors().isEmpty()) {
        throw new IllegalStateException("Resource failed to parse: " + resource.getErrors());
      }
    }

    List<Object> links = new ArrayList<>();
    Boolean referenceUnique = null;
    for (var resource : resources.getResources()) {
      var objects = resource.getAllContents();
      while (objects.hasNext()) {
        var object = objects.next();
        if (!object.eClass().getName().equals(OWNER_CLASS)) {
          continue;
        }
        var value = feature(object, REFERENCE_FEATURE);
        var owner = feature(object, "name");
        if (MANY_REFERENCES) {
          referenceUnique = object.eClass().getEStructuralFeature(REFERENCE_FEATURE).isUnique();
          List<Object> targets = new ArrayList<>();
          for (var target : (List<?>) value) {
            targets.add(targetIdentity((EObject) target));
          }
          links.add(fields("resource", resource.getURI().toString(), "owner", owner, "targets", targets));
        } else {
          links.add(fields("resource", resource.getURI().toString(), "owner", owner,
                           "target", targetIdentity((EObject) value)));
        }
      }
    }
    List<Object> diagnostics = new ArrayList<>();
    for (var resource : resources.getResources()) {
      for (var error : resource.getErrors()) {
        var diagnostic = (org.eclipse.xtext.diagnostics.Diagnostic) error;
        diagnostics.add(fields("resource", resource.getURI().toString(),
                               "start", diagnostic.getOffset(),
                               "end", diagnostic.getOffset() + diagnostic.getLength()));
      }
    }
    var result = fields("links", links, "link_diagnostics", diagnostics);
    if (MANY_REFERENCES) {
      result.put("reference_unique", referenceUnique);
    }
    System.out.println(json(result));
  }
}
