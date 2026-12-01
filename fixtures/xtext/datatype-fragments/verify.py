"""Replay datatype rule corpora with the pinned Xtext generator stack."""

import argparse
import hashlib
from itertools import groupby
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
from urllib.parse import urlsplit
from urllib.request import url2pathname
from xml.etree import ElementTree


def resource_set_text(case):
    text = "\x1e".join(case["sources"])
    if "visible_resources" in case:
        rows = [",".join(map(str, row)) for row in case["visible_resources"]]
        return ";".join(rows) + "\x1d" + text
    return text


def preserve_isolated_string_units(value):
    if isinstance(value, str):
        try:
            value.encode("utf-8")
        except UnicodeEncodeError:
            data = value.encode("utf-16-le", errors="surrogatepass")
            return {"utf16_units": [
                int.from_bytes(data[i:i + 2], "little") for i in range(0, len(data), 2)
            ]}
    elif isinstance(value, list):
        return [preserve_isolated_string_units(item) for item in value]
    elif isinstance(value, dict):
        return {key: preserve_isolated_string_units(item) for key, item in value.items()}
    return value


def generated_name_binding(output, entry):
    *namespace, name = entry.split(".")
    parser = (output / entry / "src-gen" / Path(*namespace)
              / "parser/antlr/internal" / f"Internal{name}.g")
    grammar = parser.read_text(encoding="utf-8")
    model = grammar.split("\nruleModel returns", 1)[1].split("\n;", 1)[0]
    symbol, = re.findall(r"\blv_name_\d+_\d+=(\w+)", model)
    target, = re.findall(r'\blv_name_\d+_\d+,\s*"([^"]+)"', model)
    body = grammar.split(f"\n{symbol} returns", 1)[1].split("\n;", 1)[0]
    keyword, = re.findall(r"\bkw='(\w+)'", body)
    return {"rule": symbol, "target": target, "keyword": keyword}


def generated_package(output, entry, namespace=None):
    packages = (
        ElementTree.parse(ecore).getroot()
        for ecore in (output / entry / "model" / "generated").glob("*.ecore")
    )
    package, = (
        package for package in packages
        if namespace is None or package.attrib["nsURI"] == namespace
    )
    return package


def generated_feature_order(output, entry, namespace=None):
    package = generated_package(output, entry, namespace)
    xsi_type = "{http://www.w3.org/2001/XMLSchema-instance}type"
    return {
        classifier.attrib["name"]: [
            feature.attrib["name"] for feature in classifier.findall("eStructuralFeatures")
        ]
        for classifier in package.findall("eClassifiers")
        if classifier.attrib[xsi_type].endswith(":EClass")
    }


def generated_features(output, entry, expected, namespace=None):
    xsi_type = "{http://www.w3.org/2001/XMLSchema-instance}type"
    packages = {}
    rows = []
    for row in expected:
        owner_namespace = row.get("namespace", namespace)
        if owner_namespace not in packages:
            packages[owner_namespace] = generated_package(output, entry, owner_namespace)
        package = packages[owner_namespace]
        owner, name = row["owner"], row["name"]
        classifier = package.find(f"./eClassifiers[@name='{owner}']")
        feature = classifier.find(f"./eStructuralFeatures[@name='{name}']")
        attributes = feature.attrib
        target = attributes["eType"].split()[-1]
        if target.startswith("file:"):
            uri = urlsplit(target)
            imported = ElementTree.parse(Path(url2pathname(uri.path))).getroot()
            target = imported.attrib["nsURI"] + "#" + uri.fragment
        actual = {
            "owner": owner, "name": name,
            "type": package.attrib["nsURI"] + target if target.startswith("#") else target,
            "reference": attributes[xsi_type].endswith(":EReference"),
            "containment": attributes.get("containment", "false") == "true",
            "lower": int(attributes.get("lowerBound", "0")),
            "upper": int(attributes.get("upperBound", "1")),
            "unique": attributes.get("unique", "true") == "true",
        }
        if "namespace" in row:
            actual["namespace"] = package.attrib["nsURI"]
        rows.append(actual)
    return rows


def scalar_entry_observations(
    fixture, output, grammar, cases, jdk, *, code_units=False, parser_wrapper=False,
):
    commands = json.loads((output / "commands.json").read_bytes())
    runtime = next(
        command for row in commands
        if (command := row["command"])[3:4] == ["intersect.oracle.FullRuntime"]
        and command[5:6] == [grammar]
    )
    adapter = output / ("entry-units-adapter" if code_units else "nullable-entry-adapter")
    adapter.mkdir(exist_ok=True)
    oracle = fixture.parent / "parameter-entry-contexts/ScalarEntryOracle.java"
    if code_units or parser_wrapper:
        source = oracle.read_text(encoding="utf-8")
        oracle = adapter / oracle.name
    if code_units:
        anchor = 'result.put("value",value instanceof EObject?RuntimeOracle.model((EObject)value):value);'
        if source.count(anchor) != 1:
            raise AssertionError("Missing generated entry value projection")
        source = source.replace(anchor,
            'result.put("value", value instanceof String s ? s.chars().boxed().toList() : value);'
        )
    if parser_wrapper:
        # Keep the method's raw return and observe syntax through the public parser.
        anchor = 'result.put("errors",errors);'
        if source.count(anchor) != 1:
            raise AssertionError("Missing generated entry syntax projection")
        source = source.replace(anchor, """
      var grammar=injector.getInstance(org.eclipse.xtext.IGrammarAccess.class).getGrammar();
      var rule=(org.eclipse.xtext.ParserRule)org.eclipse.xtext.GrammarUtil.findRuleForName(grammar,args[2]);
      var wrapped=injector.getInstance(IParser.class).parse(rule,new java.io.StringReader(args[3]));
      errors.clear();
      for(var node:wrapped.getSyntaxErrors()) {
        errors.add(fields("message",node.getSyntaxErrorMessage().getMessage(),"start",node.getOffset(),"end",node.getEndOffset()));
      }
      result.put("errors",errors);
""")
    if code_units or parser_wrapper:
        oracle.write_text(source, encoding="utf-8")
    classpath = runtime[2]
    javac = jdk / "bin" / ("javac.exe" if os.name == "nt" else "javac")
    subprocess.run([str(javac), "-cp", classpath, "-d", str(adapter), str(oracle)], check=True)
    for expected in cases:
        result = subprocess.run([
            runtime[0], "-cp", os.pathsep.join((str(adapter), classpath)),
            "intersect.oracle.ScalarEntryOracle", *runtime[4:6], expected.get("entry", "Text"), expected["text"],
        ], capture_output=True, check=True, encoding="utf-8")
        row = json.loads(result.stdout)
        if row["exception"] is not None or row["declared_return_type"] != "java.lang.String":
            raise AssertionError(row)
        actual = {
            "text": row["text"], "accepted": not row["errors"], "value": row["value"],
            "syntax_spans": [[error["start"], error["end"]] for error in row["errors"]],
        }
        if code_units or "entry" in expected:
            actual["entry"] = row["entry"]
        if "syntax_messages" in expected:
            actual["syntax_messages"] = [error["message"] for error in row["errors"]]
        yield actual


def prepare_generation_workflow(producer):
    # Keep declaration-only parents separate from full parser generation.
    path = producer / "produce.py"
    original = path.read_text(encoding="utf-8")
    start = original.index("languages=''.join(")
    end = original.index(";workflow=", start)
    fragments = (
        "grammarAccess.GrammarAccessFragment2 {}",
        "validation.ValidatorFragment2 { generateDeprecationValidation = false }",
        "ecore.EMFGeneratorFragment2 {}",
        "scoping.ImportNamespacesScopingFragment2 {}",
        "serializer.SerializerFragment2 { generateStub = false }",
    )
    library = "".join(f"      fragment = {fragment}\n" for fragment in fragments)
    replacement = f"""languages=''.join(
  ('    language = XtextGeneratorLanguage {{\\n'
   if c.get('library_parents') and s['grammar'] != c['entry'] else '    language = StandardLanguage {{\\n')
  + '      name = "'+s['grammar']+'"\\n'
  + '      fileExtensions = "lexicaltest"\\n'
  + '      referencedResource = "'+gm.as_uri()+'"\\n'
  + ('      referencedResource = "'+c['standard_ecore_genmodel']+'"\\n'
     if c.get('standard_ecore_genmodel') else '')
  + ({library!r} if c.get('library_parents') and s['grammar'] != c['entry'] else
     ('      parserGenerator = {{ options = {{'
      + (' ignoreCase = true' if c.get('case_insensitive_keywords') else '')
      + (' backtrack = true' if c.get('parser_backtracking') else '')
      + (' k = ' + str(c['parser_lookahead']) if 'parser_lookahead' in c else '')
      + ' }} }}\\n'
      if c.get('case_insensitive_keywords') or c.get('parser_backtracking')
         or 'parser_lookahead' in c else '')
     + '      serializer = {{ generateStub = false }}\\n'
     '      validator = {{ generateDeprecationValidation = false }}\\n')
  + '    }}\\n' for s in c['sources'])"""
    path.write_text(original[:start] + replacement + original[end:], encoding="utf-8")


def replace_once(text, anchor, replacement):
    if text.count(anchor) != 1:
        raise AssertionError(f"Expected one occurrence in the pinned oracle source: {anchor}")
    return text.replace(anchor, replacement, 1)


def prepare_gef_dot_host(producer, observations, fixture, observation_file):
    pinned = fixture.parents[1] / "compatibility/upstream/eclipse-gef-dot"
    full = pinned / "full"
    entry = "org.eclipse.gef.dot.internal.language.Dot.xtext"
    if len(observations) != 1 or observations[0]["grammar"] != entry:
        raise AssertionError("The GEF DOT converter requires the pinned DOT entry")
    observation = observations[0]
    host_names = ("ID.java", "DotTerminalConverters.java", "DotIDValueConverter.java")
    manifest = json.loads((pinned / "provenance.json").read_bytes())
    receipts = {item["file"]: item["sha256"] for item in manifest["files"]}
    for name in ("Dot.xtext", "DotTerminals.ecore", *host_names):
        source = full / name
        if hashlib.sha256(source.read_bytes()).hexdigest() != receipts[f"full/{name}"]:
            raise AssertionError(f"Pinned GEF source differs: {name}")
    imported = observation_file.parent / "DotTerminals.ecore"
    if (observation["source"].encode("utf-8") != (full / "Dot.xtext").read_bytes()
            or observation.get("metamodel") != "DotTerminals.ecore"
            or imported.read_bytes() != (full / "DotTerminals.ecore").read_bytes()):
        raise AssertionError("The DOT grammar or imported Ecore differs from the pinned sources")

    host = producer / "inputs" / "gef-dot-host"
    host.mkdir()
    for name in host_names:
        shutil.copyfile(full / name, host / name)

    script = producer / "produce.py"
    text = script.read_text(encoding="utf-8")
    host_sources = "sorted((HERE/'inputs/gef-dot-host').glob('*.java'))"
    text = replace_once(text, "adapter=out/'adapter';v=compile([HERE/'BuildProvider.java'",
                        "adapter=out/'adapter';v=compile([HERE/'inputs/gef-dot-host/ID.java',HERE/'BuildProvider.java'")
    text = replace_once(text, "compile(sorted(provider.glob('src-gen/**/*.java')),cp,provider/'classes')",
                        f"compile(sorted(provider.glob('src-gen/**/*.java'))+{host_sources},cp,provider/'classes')")
    binding = '''
package org.eclipse.gef.dot.internal.language;

public class DotRuntimeModule extends AbstractDotRuntimeModule {
    @Override
    public Class<? extends org.eclipse.xtext.conversion.IValueConverterService> bindIValueConverterService() {
        return org.eclipse.gef.dot.internal.language.terminals.DotTerminalConverters.class;
    }
}
'''
    anchor = "  v=compile(sorted(project.glob('src/**/*.java'))"
    text = replace_once(text, anchor,
                        "  module=src/'org/eclipse/gef/dot/internal/language/DotRuntimeModule.java'\n"
                        "  assert module.is_file()\n"
                        f"  module.write_text({binding!r},encoding='utf-8')\n"
                        + anchor)
    script.write_text(text, encoding="utf-8")
    projection = producer / "inputs" / "RuntimeOracle.java"
    text = projection.read_text(encoding="utf-8")
    projection.write_text(replace_once(text, "    return value;", '''
    if (value instanceof org.eclipse.gef.dot.internal.language.terminals.ID id) {
        return fields("kind", id.getType().name(), "text", id.toString(), "value", id.toValue());
    }
    return value;'''), encoding="utf-8")


def prepare_gef_font_name(producer, observations, fixture, observation_file):
    pinned = fixture.parents[1] / "compatibility/upstream/eclipse-gef-dot"
    font = pinned / "font-name"
    entry = "org.eclipse.gef.dot.internal.language.DotFontName.xtext"
    if len(observations) != 1 or observations[0]["grammar"] != entry:
        raise AssertionError("The GEF font-name replay requires its pinned entry")
    row = observations[0]
    mode = row["gef_font_name_mode"]
    if mode not in {"default", "gef"}:
        raise AssertionError(f"Unknown font-name runtime mode: {mode}")
    alias = "PostScriptFontAlias.java"
    codecs = ("DotFontNameConverters.java", "DotFontNameParserCustom.java")
    receipts = {item["file"]: item["sha256"] for item in
                json.loads((pinned / "provenance.json").read_bytes())["files"]}
    for name in ("DotFontName.xtext", "DotFontName.ecore", alias, *codecs):
        if hashlib.sha256((font / name).read_bytes()).hexdigest() != receipts[f"font-name/{name}"]:
            raise AssertionError(f"Pinned GEF font-name source differs: {name}")
    if (row["source"].encode("utf-8") != (font / "DotFontName.xtext").read_bytes()
            or row.get("metamodel") != "DotFontName.ecore"
            or (observation_file.parent / "DotFontName.ecore").read_bytes()
                != (font / "DotFontName.ecore").read_bytes()):
        raise AssertionError("The font-name grammar or Ecore differs from its pinned sources")

    host = producer / "inputs" / "gef-font-name"
    host.mkdir()
    for name in (alias, *(codecs if mode == "gef" else ())):
        shutil.copyfile(font / name, host / name)

    provider = producer / "BuildProvider.java"
    provider.write_text(replace_once(provider.read_text(encoding="utf-8"),
        'setBasePackage("oracle.provider")',
        'setBasePackage("org.eclipse.gef.dot.internal.language")'), encoding="utf-8")
    projection = producer / "inputs" / "RuntimeOracle.java"
    projection.write_text(replace_once(projection.read_text(encoding="utf-8"), "    return value;",
        "    if (value instanceof Enum<?> enumValue) return enumValue.name();\n    return value;"),
        encoding="utf-8")

    script = producer / "produce.py"
    text = replace_once(script.read_text(encoding="utf-8"),
        "compile(sorted(provider.glob('src-gen/**/*.java')),cp,provider/'classes')",
        f"compile(sorted(provider.glob('src-gen/**/*.java'))+[HERE/'inputs/gef-font-name/{alias}'],cp,provider/'classes')")
    if mode == "gef":
        binding = '''
package org.eclipse.gef.dot.internal.language;

public class DotFontNameRuntimeModule extends AbstractDotFontNameRuntimeModule {
    @Override public Class<? extends org.eclipse.xtext.conversion.IValueConverterService> bindIValueConverterService() {
        return org.eclipse.gef.dot.internal.language.fontname.DotFontNameConverters.class;
    }
    @Override public Class<? extends org.eclipse.xtext.parser.IParser> bindIParser() {
        return org.eclipse.gef.dot.internal.language.fontname.DotFontNameParserCustom.class;
    }
}
'''
        anchor = "  v=compile(sorted(project.glob('src/**/*.java'))"
        text = replace_once(text, anchor,
            "  module=src/'org/eclipse/gef/dot/internal/language/DotFontNameRuntimeModule.java'\n"
            "  assert module.is_file()\n"
            f"  module.write_text({binding!r},encoding='utf-8')\n"
            f"  for name in {codecs!r}:\n"
            "   target=module.parent/'fontname'/name\n"
            "   target.parent.mkdir(exist_ok=True)\n"
            "   shutil.copyfile(HERE/'inputs/gef-font-name'/name,target)\n"
            + anchor)
    script.write_text(text, encoding="utf-8")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--jdk", type=Path, required=True)
    parser.add_argument("--maven-cache", type=Path, required=True)
    parser.add_argument("--work-dir", type=Path, required=True)
    fixture = Path(__file__).resolve().parent
    parser.add_argument("--observations", type=Path, default=fixture / "observations.json")
    parser.add_argument("--check-canonical-outputs", action="store_true",
                        help="Reparse recorded Intersect canonical outputs with the Java oracle")
    parser.add_argument("--raw-validation-order", action="store_true",
                        help="Compare diagnostics in the order emitted by Xtext's resource validator")
    parser.add_argument("--nullable-entry-observations", type=Path)
    parser.add_argument("--named-entry-observations", type=Path)
    parser.add_argument("--scalar-entry-unit-observations", type=Path)
    args = parser.parse_args()

    observations = json.loads(args.observations.read_bytes())
    canonical_count = 0
    if args.check_canonical_outputs:
        for observation in observations:
            originals = {case["text"]: case for case in observation["cases"]}
            for source, rendered in observation.get("canonical_outputs", {}).items():
                original = originals[source]
                if not original["accepted"] or original.get("link_diagnostics"):
                    raise AssertionError(f"Canonical output requires an accepted model: {source}")
                observation["cases"].append({
                    "text": rendered,
                    "accepted": True,
                    "model": original["model"],
                    "syntax_diagnostics": [],
                })
                canonical_count += 1
        if not canonical_count:
            parser.error("--check-canonical-outputs requires recorded canonical outputs")
    original = fixture.parent / "full-generated-lexical"
    work = args.work_dir.resolve()
    if work.is_relative_to(fixture.parents[1]):
        parser.error("--work-dir must be a new directory outside fixtures")
    work.mkdir(parents=True)
    producer = work / "fixtures" / "xtext" / "datatype-fragments"
    inputs = producer / "inputs"
    inputs.mkdir(parents=True)
    for name in ("BuildProvider.java", "FullRuntime.java", "produce.py"):
        shutil.copyfile(original / name, producer / name)
    # Use the generated parser's default entry, which also drives resource loading.
    runtime = producer / "FullRuntime.java"
    adapter = runtime.read_text(encoding="utf-8")
    runtime.write_text(
        replace_once(
            adapter,
            "var grammar=injector.getInstance(IGrammarAccess.class).getGrammar();"
            'var rule=(ParserRule)GrammarUtil.findRuleForName(grammar,"Model");'
            "var parsed=injector.getInstance(IParser.class).parse(rule,new StringReader(text));",
            "var parsed=injector.getInstance(IParser.class).parse(new StringReader(text));",
        ),
        encoding="utf-8",
    )
    if any(row.get("entry_only_setup") for row in observations):
        if not all(
            row.get("entry_only_setup") is True
            and row.get("library_parents") is True
            and "resource_sets" not in row
            for row in observations
        ):
            raise AssertionError("Entry-only setup requires a grammar library replay")
        # Generated standalone setup initializes each parent validator. A
        # package-less library contributes no packages to register. Initialize
        # the standard Xtext infrastructure and the actual entry's generated
        # injector and registration, then use the same parser and resource.
        runtime.write_text(
            replace_once(
                runtime.read_text(encoding="utf-8"),
                "var injector=setup.createInjectorAndDoEMFRegistration();",
                "new XtextStandaloneSetup().createInjectorAndDoEMFRegistration();"
                "var injector=(com.google.inject.Injector)setup.getClass()"
                '.getMethod("createInjector").invoke(setup);'
                'setup.getClass().getMethod("register",com.google.inject.Injector.class)'
                ".invoke(setup,injector);",
            ),
            encoding="utf-8",
        )
    if any(row.get("library_parents") or row.get("standard_ecore_genmodel")
           or row.get("case_insensitive_keywords") or row.get("parser_backtracking")
           or "parser_lookahead" in row for row in observations):
        prepare_generation_workflow(producer)
    if any("resource_sets" in observation for observation in observations):
        runtime = producer / "FullRuntime.java"
        projections = [row.get("resource_link_projection") for row in observations]
        if any(projections):
            projection = projections[0]
            if projection is None or any(row != projection for row in projections):
                raise AssertionError("Resource-set replay requires one link projection")
            adapter = (fixture.parent / "resource-index/FullRuntime.java").read_text(encoding="utf-8")
            for field, name, default in (
                ("owner_class", "OWNER_CLASS", "Feature"),
                ("feature", "REFERENCE_FEATURE", "target"),
            ):
                value = projection[field]
                if not value.isascii() or not value.isidentifier():
                    raise AssertionError(f"Invalid {field} in link projection")
                anchor = f'{name} = "{default}";'
                if adapter.count(anchor) != 1:
                    raise AssertionError(f"Missing {field} in resource-set oracle")
                adapter = adapter.replace(anchor, f"{name} = {json.dumps(value)};")
            if projection.get("many"):
                anchor = "MANY_REFERENCES = false;"
                if adapter.count(anchor) != 1:
                    raise AssertionError("Missing list-valued resource-set projection")
                adapter = adapter.replace(anchor, "MANY_REFERENCES = true;")
            runtime.write_text(adapter, encoding="utf-8")
        else:
            shutil.copyfile(args.observations.parent / "FullRuntime.java", runtime)
    for name in (
        "Generate.mwe2.template", "MetamodelOracle.java", "RuntimeOracle.java",
        "TerminalNegationOracle.java", "stack.json",
    ):
        shutil.copyfile(original / "inputs" / name, inputs / name)

    if args.raw_validation_order:
        adapter = inputs / "TerminalNegationOracle.java"
        source = adapter.read_text(encoding="utf-8")
        adapter.write_text(
            replace_once(source, "issues.sort(Comparator.comparing(TerminalNegationOracle::json));", ""),
            encoding="utf-8",
        )

    if any(
        "parent_rule_projection" in row or "parent_rule_types" in row
        for row in observations
    ):
        adapter = inputs / "TerminalNegationOracle.java"
        source = adapter.read_text(encoding="utf-8")
        anchor = '  System.out.println(json(fields("syntax",syntax,'
        if source.count(anchor) != 1:
            raise AssertionError("Could not observe the recovered parent rule tree")
        projection = """
  List<Object> parentRules=new ArrayList<>();
  List<Object> parentTypes=new ArrayList<>();
  String entryName=Files.readString(root.resolve("entry.txt"),StandardCharsets.UTF_8).trim();
  for(var item:loaded.entrySet()){
   if(item.getKey().equals(entryName))continue;
   var grammar=(Grammar)item.getValue().getContents().get(0);
   for(var rule:grammar.getRules()){
    var body=rule.getAlternatives();
    var bodyNode=body==null?null:org.eclipse.xtext.nodemodel.util.NodeModelUtils.getNode(body);
    List<Object> calls=new ArrayList<>();
    var entries=rule.eAllContents();
    while(entries.hasNext()){
     if(entries.next() instanceof RuleCall call){
      var token=org.eclipse.xtext.nodemodel.util.NodeModelUtils.getNode(call);
      calls.add(fields("text",token==null?null:token.getText(),
        "resolved",call.getRule()!=null&&!call.getRule().eIsProxy()));
     }
    }
    var parameters=rule instanceof ParserRule parser?
      parser.getParameters().stream().map(Parameter::getName).toList():List.of();
    var type=rule.getType();
    var classifier=type==null?null:type.getClassifier();
    var typePackage=classifier==null?null:classifier.getEPackage();
    parentTypes.add(fields("source",item.getKey(),"name",rule.getName(),
      "classifier",classifier==null?null:classifier.getName(),
      "kind",classifier==null?null:classifier.eClass().getName(),
      "namespace",typePackage==null?null:typePackage.getNsURI(),
      "proxy",classifier!=null&&classifier.eIsProxy()));
    parentRules.add(fields("source",item.getKey(),"name",rule.getName(),
      "body",bodyNode==null?null:bodyNode.getText(),"parameters",parameters,"calls",calls));
   }
  }
"""
        adapter.write_text(
            source.replace(anchor, projection + '  System.out.println(json(fields("parent_rules",parentRules,"parent_rule_types",parentTypes,"syntax",syntax,'),
            encoding="utf-8",
        )

    if any(row.get("document_leaves") for row in observations):
        runtime = producer / "FullRuntime.java"
        adapter = runtime.read_text(encoding="utf-8")
        anchor = 'result.put("resource",fields("accepted",root!=null&&errors.isEmpty()'
        if adapter.count(anchor) != 1:
            raise AssertionError("Could not observe the document's parse-tree leaves")
        projection = """
        List<Object> documentLeaves = new ArrayList<>();
        var parseResult = ((org.eclipse.xtext.resource.XtextResource)resource).getParseResult();
        if (parseResult != null) for (var leaf : parseResult.getRootNode().getLeafNodes()) {
            documentLeaves.add(fields("text", leaf.getText(), "hidden", leaf.isHidden(),
                "utf16_start", leaf.getOffset(), "utf16_end", leaf.getEndOffset(),
                "syntax_error", leaf.getSyntaxErrorMessage() == null ? null : leaf.getSyntaxErrorMessage().getMessage()));
        }
        """
        adapter = adapter.replace(anchor, projection + anchor)
        adapter = adapter.replace('"leaves",leaves,"failure",null', '"leaves",leaves,"document_leaves",documentLeaves,"failure",null')
        runtime.write_text(adapter, encoding="utf-8")

    # Extend the scratch adapter to project enum and character values. The archived producer
    # and its original source receipts remain independently replayable.
    runtime = inputs / "RuntimeOracle.java"
    adapter = runtime.read_text(encoding="utf-8")
    anchor = "    if(value instanceof EObject) {"
    if adapter.count(anchor) != 1:
        raise AssertionError("Could not extend generated-model value projection")
    scalar_projection = (
        "    if(value instanceof Character character) return character.toString();\n"
        "    if(value instanceof org.eclipse.emf.common.util.Enumerator literal) {\n"
        '      return fields("name",literal.getName(),"literal",literal.getLiteral(),"value",literal.getValue());\n'
        "    }\n"
    )
    exact_scalars = any(row.get("exact_scalar_projection") for row in observations)
    if any(row.get("float_bits_projection") for row in observations):
        scalar_projection += (
            "    if(value instanceof Double number) {\n"
            '      return fields("kind","float64","bits",'
            'String.format(java.util.Locale.ROOT,"%016x",Double.doubleToRawLongBits(number)));\n'
            "    }\n"
            "    if(value instanceof Float number) {\n"
            '      return fields("kind","float32","bits",'
            'String.format(java.util.Locale.ROOT,"%08x",Float.floatToRawIntBits(number)));\n'
            "    }\n"
        )
    if exact_scalars or any(row.get("decimal_projection") for row in observations):
        scalar_projection += (
            "    if(value instanceof java.math.BigDecimal number) {\n"
            '      return fields("kind","decimal","coefficient",'
            'number.unscaledValue().toString(),"scale",number.scale());\n'
            "    }\n"
        )
    if exact_scalars:
        scalar_projection += (
            "    if(value instanceof java.math.BigInteger number) {\n"
            '      return fields("kind","bigint","value",number.toString());\n'
            "    }\n"
            "    if(value instanceof byte[] bytes) {\n"
            '      return fields("kind","bytes","hex",java.util.HexFormat.of().withUpperCase().formatHex(bytes));\n'
            "    }\n"
            "    if(value instanceof java.util.Date date) {\n"
            '      return fields("kind","date","milliseconds",Long.toString(date.getTime()));\n'
            "    }\n"
        )
        runtime_entry = producer / "FullRuntime.java"
        entry_source = runtime_entry.read_text(encoding="utf-8")
        entry_anchor = "public static void main(String[] args)throws Exception{"
        if entry_source.count(entry_anchor) != 1:
            raise AssertionError("Could not pin the date oracle locale and time zone")
        zone = {row.get("date_oracle_zone", "UTC") for row in observations}
        if len(zone) != 1:
            raise AssertionError("Exact scalar replay requires a single reference time zone")
        zone_id = json.dumps(zone.pop())
        runtime_entry.write_text(entry_source.replace(
            entry_anchor, entry_anchor + "\n  java.util.Locale.setDefault(java.util.Locale.US);"
            f'\n  java.util.TimeZone.setDefault(java.util.TimeZone.getTimeZone(java.time.ZoneId.of({zone_id})));',
        ), encoding="utf-8")
    runtime.write_text(adapter.replace(anchor, scalar_projection + anchor), encoding="utf-8")

    observe_set_state = any("set_state" in case for row in observations for case in row["cases"])
    if observe_set_state:
        adapter = runtime.read_text(encoding="utf-8")
        anchor = 'result.add(fields("class",identity(current.eClass()),"values",values));'
        if adapter.count(anchor) != 1:
            raise AssertionError("Could not extend generated model set-state projection")
        projection = """
      var set = new TreeSet<String>();
      for (var feature : current.eClass().getEAllStructuralFeatures()) {
        if (current.eIsSet(feature)) set.add(feature.getName());
      }
      result.add(fields("class",identity(current.eClass()),"values",values,"set_state",set));
"""
        runtime.write_text(adapter.replace(anchor, projection), encoding="utf-8")

    if any(row.get("java_object_projection") for row in observations):
        adapter = runtime.read_text(encoding="utf-8")
        anchor = "for(var feature:current.eClass().getEAllStructuralFeatures())values.put(feature.getName(),wire(current.eGet(feature),ids));"
        if adapter.count(anchor) != 1:
            raise AssertionError("Could not extend generated EJavaObject observation")
        projection = """
      for (var feature : current.eClass().getEAllStructuralFeatures()) {
        Object value = current.eGet(feature);
        if (feature.getEType() == EcorePackage.Literals.EJAVA_OBJECT && feature.isMany()) {
          var projected = new ArrayList<Object>();
          for (Object member : (List<?>) value) {
            projected.add(member == null ? null : fields("value", wire(member, ids),
                "instance_class", member.getClass().getName(), "lexical",
                EcoreFactory.eINSTANCE.convertToString(EcorePackage.Literals.EJAVA_OBJECT, member)));
          }
          values.put(feature.getName(), projected);
        } else if (feature.getEType() == EcorePackage.Literals.EJAVA_OBJECT && value != null) {
          values.put(feature.getName(), fields("value", wire(value, ids),
              "instance_class", value.getClass().getName(), "lexical",
              EcoreFactory.eINSTANCE.convertToString(EcorePackage.Literals.EJAVA_OBJECT, value)));
        } else {
          values.put(feature.getName(), wire(value, ids));
        }
      }
"""
        runtime.write_text(adapter.replace(anchor, projection), encoding="utf-8")

    if any("resource_index" in case for row in observations for case in row["cases"]):
        runtime = producer / "FullRuntime.java"
        adapter = runtime.read_text(encoding="utf-8")
        anchor = "List<Object> errors=new ArrayList<>();for(var d:resource.getErrors())"
        if adapter.count(anchor) != 1:
            raise AssertionError("Could not extend generated resource observation")
        index_projection = """
    var manager=injector.getInstance(org.eclipse.xtext.resource.IResourceDescription.Manager.class);
    List<Object> descriptions=new ArrayList<>();
    for(var description:manager.getResourceDescription(resource).getExportedObjects()) {
      descriptions.add(fields("name",description.getName().getSegments(),"class",description.getEClass().getName()));
    }
    result.put("resource_index",descriptions);
    """
        runtime.write_text(adapter.replace(anchor, index_projection + anchor), encoding="utf-8")

    if any("link_diagnostics" in case for row in observations for case in row["cases"]):
        runtime = producer / "FullRuntime.java"
        source = runtime.read_text(encoding="utf-8")
        anchor = "  System.out.println(TerminalNegationOracle.json(result));"
        if source.count(anchor) != 1:
            raise AssertionError("Could not extend generated linking observation")
        validation = """
  var issues = injector.getInstance(IResourceValidator.class)
      .validate(resource, CheckMode.ALL, CancelIndicator.NullImpl);
  var linking = new ArrayList<Object>();
  for (var issue : issues) {
    if ("org.eclipse.xtext.diagnostics.Diagnostic.Linking".equals(issue.getCode())) {
      linking.add(fields("utf16_start", issue.getOffset(),
          "utf16_end", issue.getOffset() + issue.getLength()));
    }
  }
  result.put("link_diagnostics", linking);
"""
        runtime.write_text(source.replace(anchor, validation + anchor), encoding="utf-8")

    reference_features = {row.get("root_reference_feature") for row in observations}
    if reference_features - {None}:
        if len(reference_features) != 1 or None in reference_features:
            raise AssertionError("Reference occurrence replay requires one root feature")
        feature = json.dumps(reference_features.pop())
        runtime = producer / "FullRuntime.java"
        source = runtime.read_text(encoding="utf-8")
        anchor = '  result.put("link_diagnostics", linking);'
        if source.count(anchor) != 1:
            raise AssertionError("Reference occurrence replay requires link diagnostics")
        projection = """
  var rawResource = (Map<?, ?>) result.get("resource");
  boolean accepted = Boolean.TRUE.equals(rawResource.get("accepted"));
  result.put("validated_accepted", accepted && issues.stream().noneMatch(issue ->
      issue.getSeverity() == org.eclipse.xtext.diagnostics.Severity.ERROR));
  var occurrences = new ArrayList<Object>();
  if (accepted) {
    var root = resource.getContents().get(0);
    var feature = (EReference) root.eClass().getEStructuralFeature(REFERENCE_FEATURE);
    var targets = (List<?>) root.eGet(feature);
    var nodes = NodeModelUtils.findNodesForFeature(root, feature);
    if (targets.size() != nodes.size()) throw new IllegalStateException("Reference occurrence count differs");
    var helper = injector.getInstance(org.eclipse.xtext.linking.impl.LinkingHelper.class);
    for (int index = 0; index < nodes.size(); index++) {
      var node = nodes.get(index);
      int start = -1, end = -1;
      for (var leaf : node.getLeafNodes()) {
        if (!leaf.isHidden()) {
          if (start == -1) start = leaf.getOffset();
          end = leaf.getEndOffset();
        }
      }
      occurrences.add(fields("index", index, "spelling", helper.getCrossRefNodeAsString(node, true),
          "utf16_start", start, "utf16_end", end, "target", feature.getEReferenceType().getName(),
          "unresolved", ((EObject) targets.get(index)).eIsProxy()));
    }
  }
  result.put("reference_occurrences", occurrences);
"""
        runtime.write_text(source.replace(anchor, anchor + projection.replace("REFERENCE_FEATURE", feature)),
                           encoding="utf-8")

    if any("structural_validation" in case for row in observations for case in row["cases"]):
        runtime = producer / "FullRuntime.java"
        adapter = runtime.read_text(encoding="utf-8")
        anchor = '"leaves",leaves,"failure",null));}catch(Throwable t)'
        if adapter.count(anchor) != 1:
            raise AssertionError("Could not extend generated structural validation")
        validation = """
    var structural = new ArrayList<Object>();
    if (root != null) {
      var diagnostic = org.eclipse.emf.ecore.util.Diagnostician.INSTANCE.validate(root);
      for (var problem : diagnostic.getChildren()) {
        var features = problem.getData().stream()
            .filter(EStructuralFeature.class::isInstance)
            .map(EStructuralFeature.class::cast).map(EStructuralFeature::getName).toList();
        structural.add(fields("severity", problem.getSeverity(), "code", problem.getCode(),
            "features", features));
      }
    }
    result.put("structural_validation", structural);
"""
        with_validation = anchor.replace("}catch", validation + "}catch")
        runtime.write_text(adapter.replace(anchor, with_validation), encoding="utf-8")

    standard_ecore_genmodel = None
    if any(row.get("standard_ecore_genmodel") for row in observations):
        stack = json.loads((inputs / "stack.json").read_bytes())
        ecore_jar, = (
            args.maven_cache.resolve() / jar["path"] for jar in stack["jars"]
            if Path(jar["path"]).parent.parent.name == "org.eclipse.emf.ecore"
        )
        standard_ecore_genmodel = f"jar:{ecore_jar.as_uri()}!/model/Ecore.genmodel"
    cases = []
    for observation in observations:
        entry = observation["grammar"].removesuffix(".xtext")
        if entry == observation["grammar"] or not all(part.isidentifier() for part in entry.split(".")):
            raise AssertionError(f"Invalid entry grammar filename: {observation['grammar']}")
        directory = inputs / entry
        directory.mkdir()
        sources = []
        for grammar in [*observation.get("parents", []), observation]:
            filename = grammar["grammar"]
            name = filename.removesuffix(".xtext")
            if name == filename or not all(part.isidentifier() for part in name.split(".")):
                raise AssertionError(f"Invalid grammar filename: {filename}")
            (directory / filename).write_bytes(grammar["source"].encode("utf-8"))
            sources.append({"grammar": name, "file": filename})
        metamodel = observation.get("metamodel")
        if metamodel is None:
            model = original / "inputs/multichar/imported.ecore"
        else:
            if Path(metamodel).name != metamodel or not metamodel.endswith(".ecore"):
                raise AssertionError(f"Invalid metamodel filename: {metamodel}")
            model = args.observations.parent / metamodel
        shutil.copyfile(model, directory / "imported.ecore")
        texts = [row["text"] for row in observation["cases"]]
        texts.extend(resource_set_text(row) for row in observation.get("resource_sets", []))
        if "parser_lookahead" in observation:
            lookahead = observation["parser_lookahead"]
            if type(lookahead) is not int or not 0 <= lookahead <= 2**31 - 1:
                raise AssertionError(f"Invalid parser lookahead limit: {lookahead!r}")
        cases.append({
            "id": entry, "entry": entry, "sources": sources,
            "inputs": texts,
            "library_parents": observation.get("library_parents", False),
            **({"case_insensitive_keywords": True} if observation.get("case_insensitive_keywords") else {}),
            **({"parser_backtracking": True} if observation.get("parser_backtracking") else {}),
            **({"parser_lookahead": observation["parser_lookahead"]}
               if "parser_lookahead" in observation else {}),
            **({"standard_ecore_genmodel": standard_ecore_genmodel}
               if observation.get("standard_ecore_genmodel") else {}),
        })
    (inputs / "cases.json").write_text(json.dumps(cases), encoding="utf-8")
    if any(row.get("gef_dot_host") for row in observations):
        prepare_gef_dot_host(producer, observations, fixture, args.observations)
    if any("gef_font_name_mode" in row for row in observations):
        prepare_gef_font_name(producer, observations, fixture, args.observations)
    pins = {
        path.relative_to(inputs).as_posix(): hashlib.sha256(path.read_bytes()).hexdigest()
        for path in sorted(inputs.rglob("*"))
        if path.is_file()
    }
    (inputs / "pins.json").write_text(json.dumps(pins), encoding="utf-8")

    output = work / "generated"
    subprocess.run([
        sys.executable, "-B", str(producer / "produce.py"), "--output", str(output),
        "--jdk", str(args.jdk.resolve()), "--maven-cache", str(args.maven_cache.resolve()),
    ], check=True)
    results = json.loads((output / "observations.json").read_bytes())
    commands = json.loads((output / "commands.json").read_bytes())
    if len(results) != len(observations):
        raise AssertionError("Java grammar count differs")
    for expected, result in zip(observations, results, strict=True):
        if result["entry"] + ".xtext" != expected["grammar"]:
            raise AssertionError(f"Java grammar identity differs: {expected['grammar']}")
        if "parent_rule_projection" in expected:
            projected = result["metadata"]["observation"]["parent_rules"]
            if projected != expected["parent_rule_projection"]:
                raise AssertionError((result["entry"], projected, expected["parent_rule_projection"]))
        if "parent_rule_types" in expected:
            types = result["metadata"]["observation"]["parent_rule_types"]
            if types != expected["parent_rule_types"]:
                raise AssertionError((result["entry"], types, expected["parent_rule_types"]))
        if "generated_feature_order" in expected:
            order = generated_feature_order(output, result["entry"], expected.get("generated_namespace"))
            assert order == expected["generated_feature_order"], (result["entry"], order)
        if expected.get("grammar_validation_clean"):
            metadata = result["metadata"]
            grammar = metadata["observation"]
            if (
                metadata["exit_code"] != 0
                or grammar["linking_failure"] is not None
                or grammar["translation_failure"] is not None
                or any(row["errors"] for row in grammar["syntax"] + grammar["linking"])
                or any(
                    row["failure"] is not None
                    or any(issue["severity"] == "ERROR" for issue in row["issues"])
                    for row in grammar["validation"]
                )
            ):
                raise AssertionError((expected["grammar"], grammar))
        if failure := expected.get("provider_javac_failure"):
            provider = result["provider"]
            if (
                provider["generation_exit"] != 0
                or provider["compile_exit"] != 1
                or result["generation"] is not None
                or result["compilation"] is not None
                or result["runtime"]
                or expected["cases"]
                or failure not in (output / provider["compile_stderr"]).read_text(encoding="utf-8")
            ):
                raise AssertionError(f"Java provider compilation refusal differs: {expected['grammar']}")
            continue
        if "grammar_warnings" in expected:
            codes = expected.get("grammar_warning_codes", ["org.eclipse.xtext.grammar.UsageOfDeprecatedRule"])
            warnings = [
                dict(issue, source=resource["source"])
                for resource in result["metadata"]["observation"]["validation"]
                for issue in resource["issues"]
                if issue["severity"] == "WARNING"
                and issue["code"] in codes
            ]
            key = lambda warning: (warning["source"], warning["start"], warning["message"])
            if sorted(warnings, key=key) != sorted(expected["grammar_warnings"], key=key):
                raise AssertionError((expected["grammar"], warnings, expected["grammar_warnings"]))
        if any(key in expected for key in ("antlr_errors", "antlr_refusal", "antlr_recoveries", "generator_failure")):
            launcher = next(
                row for row in commands
                if "org.eclipse.emf.mwe2.launch.runtime.Mwe2Launcher" in row["command"]
                and row["command"][-1] == f"rootPath={output / result['entry']}"
            )
            if failure := expected.get("generator_failure"):
                stdout = (output / launcher["stdout"]).read_text(encoding="utf-8")
                if (
                    result["generation"] != {"exit_code": 1, "source_unchanged": True}
                    or result["compilation"] is not None
                    or result["runtime"]
                    or failure not in stdout
                ):
                    raise AssertionError(f"Java generator failure differs: {expected['grammar']}")
                continue
            stderr = (output / launcher["stderr"]).read_text(encoding="utf-8")
            errors = [line for line in stderr.splitlines() if line.startswith("error(")]
            if refusal := expected.get("antlr_refusal"):
                if (
                    result["generation"]["exit_code"] == 0
                    or not result["generation"]["source_unchanged"]
                    or result["compilation"] is not None
                    or result["runtime"]
                    or not any(
                        line.startswith(f"error({refusal['code']}): ")
                        and line.endswith(refusal["message"])
                        for line in errors
                    )
                ):
                    raise AssertionError((result["entry"], refusal, errors))
                continue
            if (recoveries := expected.get("antlr_recoveries")) is not None:
                if len(errors) != len(recoveries) or any(
                    not (line.startswith(f"error({issue['code']}): ") and line.endswith(issue["message"]))
                    for line, issue in zip(errors, recoveries, strict=True)
                ):
                    raise AssertionError((result["entry"], recoveries, errors))
            elif errors != expected["antlr_errors"]:
                raise AssertionError((result["entry"], expected["antlr_errors"], errors))
        validation_error = expected.get("validation_error")
        if error := validation_error or expected.get("generation_error"):
            issues = result["metadata"]["observation"]["validation"]
            errors = [
                issue
                for resource in issues for issue in resource["issues"]
                if issue["severity"] == "ERROR"
            ]
            if result["runtime"] or not any(issue["message"] == error for issue in errors):
                raise AssertionError(f"Java validation refusal differs: {expected['grammar']}")
            if "validation_errors" in expected:
                baseline_errors = expected["validation_errors"]
                if args.raw_validation_order and (order := expected.get("raw_validation_error_order")) is not None:
                    if sorted(order) != list(range(len(baseline_errors))):
                        raise AssertionError(f"Invalid raw diagnostic order: {expected['grammar']}")
                    baseline_errors = [baseline_errors[index] for index in order]
                actual_errors = errors
                if any("source" in issue for issue in baseline_errors):
                    actual_errors = [
                        dict(issue, source=f"{resource['source']}.xtext")
                        for resource in issues for issue in resource["issues"]
                        if issue["severity"] == "ERROR"
                    ]
                if args.raw_validation_order and expected.get("unordered_validation_ties"):
                    def normalize_ties(issues):
                        def span(issue):
                            return issue.get("source"), issue["start"], issue["length"]
                        return [
                            issue
                            for _, tied in groupby(issues, key=span)
                            for issue in sorted(tied, key=lambda item: json.dumps(item, sort_keys=True))
                        ]
                    baseline_errors = normalize_ties(baseline_errors)
                    actual_errors = normalize_ties(actual_errors)
                if actual_errors != baseline_errors:
                    raise AssertionError((result["entry"], baseline_errors, actual_errors))
            if validation_error:
                if (
                    result["generation"] != {"exit_code": 0, "source_unchanged": True}
                    or result["compilation"] != {"exit_code": 0}
                ):
                    raise AssertionError(f"Java generation after validation differs: {expected['grammar']}")
            elif result["generation"]["exit_code"] == 0 or result["compilation"] is not None:
                raise AssertionError(f"Java generation refusal differs: {expected['grammar']}")
            expected_spans = expected.get("generation_error_spans")
            if span := expected.get("validation_error_span") or expected.get("generation_error_span"):
                expected_spans = [span]
            if expected_spans is not None:
                spans = [
                    [issue["start"], issue["start"] + issue["length"]]
                    for resource in issues
                    for issue in resource["issues"]
                    if issue["severity"] == "ERROR" and issue["message"] == error
                ]
                if spans != expected_spans:
                    raise AssertionError((result["entry"], expected_spans, spans))
            continue
        if expected.get("javac_failure"):
            if (
                result["generation"] != {"exit_code": 0, "source_unchanged": True}
                or result["compilation"] != {"exit_code": 1}
                or result["runtime"]
                or expected["cases"]
            ):
                raise AssertionError(f"Java compilation refusal differs: {expected['grammar']}")
            if binding := expected.get("generated_binding"):
                actual = generated_name_binding(output, result["entry"])
                if actual != binding:
                    raise AssertionError((result["entry"], binding, actual))
            continue
        if (
            result["generation"] != {"exit_code": 0, "source_unchanged": True}
            or result["compilation"] != {"exit_code": 0}
        ):
            raise AssertionError(f"Java generation or compilation differs: {expected['grammar']}")
        if "generated_features" in expected:
            features = generated_features(
                output, result["entry"], expected["generated_features"], expected.get("generated_namespace"),
            )
            assert features == expected["generated_features"], (result["entry"], features)
        if "resource_sets" in expected:
            for baseline, row in zip(expected["resource_sets"], result["runtime"], strict=True):
                if row["exit_code"] != 0 or row["text"] != resource_set_text(baseline):
                    raise AssertionError((result["entry"], baseline, row))
                links = row["observation"]["links"]
                if expected.get("preserve_isolated_string_units"):
                    links = preserve_isolated_string_units(links)
                if links != baseline["links"]:
                    raise AssertionError((result["entry"], baseline, row))
                if "reference_unique" in baseline:
                    assert row["observation"]["reference_unique"] == baseline["reference_unique"], row
                if (
                    "link_diagnostics" in baseline
                    and row["observation"]["link_diagnostics"] != baseline["link_diagnostics"]
                ):
                    raise AssertionError((result["entry"], baseline, row))
            continue
        for baseline, row in zip(expected["cases"], result["runtime"], strict=True):
            if "nonterminating" in baseline:
                expected_failure = baseline["nonterminating"]
                observation = row["observation"]
                timed_out = (
                    row["exit_code"] == 124 and observation is None
                    and row["timeout_seconds"] == expected_failure["timeout_seconds"]
                )
                heap_failure = expected_failure.get("heap_failure")
                exhausted_heap = (
                    heap_failure is not None and row["exit_code"] == 0 and observation is not None
                    and all(
                        not observation[stage]["accepted"]
                        and observation[stage].get("failure") == heap_failure
                        for stage in ("resource", "parser")
                    )
                )
                if row["text"] != baseline["text"] or not (timed_out or exhausted_heap):
                    raise AssertionError((result["entry"], baseline, row))
                continue
            resource = row["observation"]["resource"] if row["exit_code"] == 0 else None
            if resource is None:
                raise AssertionError(f"Missing Java resource result: {row['text']}")
            if abstract_class := baseline.get("abstract_class"):
                parser = row["observation"]["parser"]
                failure = resource["failure"]
                cause = f"Cannot create instance of abstract class '{abstract_class}'"
                if (
                    row["text"] != baseline["text"]
                    or resource["accepted"]
                    or resource["model"] is not None
                    or parser["accepted"]
                    or not failure
                    or parser["failure"] != failure
                    or failure[-1]["message"] != cause
                ):
                    raise AssertionError((result["entry"], baseline, row))
                continue
            projected = {
                "text": row["text"], "accepted": resource["accepted"], "model": resource["model"],
                "syntax_diagnostics": row["observation"]["parser"]["errors"],
            }
            if observe_set_state:
                states = [node.pop("set_state") for node in resource["model"] or []]
                if "set_state" in baseline:
                    projected["set_state"] = states
            if "leaves" in baseline:
                projected["leaves"] = resource["document_leaves" if expected.get("document_leaves") else "leaves"]
            if "resource_index" in baseline:
                projected["resource_index"] = row["observation"]["resource_index"]
            if "structural_validation" in baseline:
                projected["structural_validation"] = row["observation"]["structural_validation"]
            if "link_diagnostics" in baseline:
                projected["link_diagnostics"] = row["observation"]["link_diagnostics"]
            if "reference_occurrences" in baseline:
                projected["reference_occurrences"] = row["observation"]["reference_occurrences"]
            if "validated_accepted" in baseline:
                projected["validated_accepted"] = row["observation"]["validated_accepted"]
            if expected.get("preserve_isolated_string_units"):
                projected = preserve_isolated_string_units(projected)
            # Rust/WASM comparison settings are fixture metadata. The oracle
            # still replays the original Java message.
            recorded = {
                key: value
                for key, value in baseline.items()
                if key not in {"compare_syntax_messages", "compare_unordered_membership",
                               "compare_compact_syntax_messages", "compare_compact_syntax_ranges",
                               "compare_compact_first_lexical_message", "compact_token_limit"}
            }
            if projected != recorded:
                raise AssertionError((result["entry"], baseline, projected))
    nonterminating = sum("nonterminating" in case for item in observations for case in item["cases"])
    count = sum(len(item["cases"]) + len(item.get("resource_sets", [])) for item in observations)
    count -= nonterminating
    print(f"Verified {count} Java model cases")
    if canonical_count:
        print(f"Verified {canonical_count} canonical outputs with the Java parser")
    provider_refusals = sum("provider_javac_failure" in row for row in observations)
    if provider_refusals:
        print(f"Verified {provider_refusals} Java provider compilation refusals")
    bindings = sum("generated_binding" in item for item in observations)
    if bindings:
        print(f"Verified {bindings} rule bindings in emitted ANTLR grammars")
    if nonterminating:
        print(f"Verified {nonterminating} Java nonterminating cases")
    if args.nullable_entry_observations is not None:
        cases = json.loads(args.nullable_entry_observations.read_bytes())
        actual = list(scalar_entry_observations(fixture, output, "audit.NullableScalar", cases, args.jdk.resolve()))
        assert actual == cases, (cases, actual)
        print(f"Verified {len(cases)} Java nullable named-entry cases")
    if args.named_entry_observations is not None:
        expected = json.loads(args.named_entry_observations.read_bytes())
        cases = expected["cases"]
        actual = list(scalar_entry_observations(
            fixture, output, expected["grammar"], cases, args.jdk.resolve(),
        ))
        assert actual == cases, (cases, actual)
        print(f"Verified {len(cases)} Java named-entry cases")
    if args.scalar_entry_unit_observations is not None:
        entries = json.loads(args.scalar_entry_unit_observations.read_bytes())
        if isinstance(entries, dict):
            entries = [entries]
        count = 0
        for expected in entries:
            cases = expected["cases"]
            actual = list(scalar_entry_observations(
                fixture, output, expected["grammar"], cases, args.jdk.resolve(), code_units=True,
                parser_wrapper=expected.get("parser_wrapper", False),
            ))
            assert actual == cases, (cases, actual)
            count += len(cases)
        print(f"Verified {count} Java named-entry code-unit cases")


if __name__ == "__main__":
    main()
