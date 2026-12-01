import java.io.StringReader;
import java.util.ArrayList;
import org.eclipse.xtext.GrammarUtil;
import org.eclipse.xtext.ParserRule;
import org.eclipse.xtext.xbase.XConstructorCall;
import org.eclipse.xtext.xbase.XbaseStandaloneSetup;
import org.eclipse.xtext.xbase.parser.antlr.XbaseParser;

final class ConstructorChoice {
    public static void main(String[] inputs) {
        var injector = new XbaseStandaloneSetup().createInjectorAndDoEMFRegistration();
        var parser = injector.getInstance(XbaseParser.class);
        var grammar = parser.getGrammarAccess().getGrammar();
        var rule = (ParserRule) GrammarUtil.findRuleForName(grammar, "XConstructorCall");
        for (var input : inputs) {
            var parsed = parser.parse(rule, new StringReader(input));
            var root = (XConstructorCall) parsed.getRootASTElement();
            var arguments = root.getArguments().stream().map(a -> a.eClass().getName()).toList();
            var offsets = new ArrayList<String>();
            for (var node : parsed.getSyntaxErrors()) {
                offsets.add(Integer.toString(node.getOffset()));
            }
            System.out.println(!parsed.hasSyntaxErrors() + "\t" + String.join(",", arguments)
                + "\t" + String.join(",", offsets));
        }
    }
}
