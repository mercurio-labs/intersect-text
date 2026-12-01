package org.eclipse.gef.dot.internal.language;
import com.google.inject.Binder;
import com.google.inject.name.Names;
import org.eclipse.xtext.parser.antlr.Lexer;
import org.eclipse.xtext.parser.antlr.LexerBindings;
import org.eclipse.gef.dot.internal.language.parser.antlr.lexer.CustomInternalDotHtmlLabelLexer;
public class DotHtmlLabelRuntimeModule extends AbstractDotHtmlLabelRuntimeModule {
    @Override public Class<? extends Lexer> bindLexer() {
        return CustomInternalDotHtmlLabelLexer.class;
    }
    @Override public void configureRuntimeLexer(Binder binder) {
        binder.bind(Lexer.class).annotatedWith(Names.named(LexerBindings.RUNTIME))
            .to(CustomInternalDotHtmlLabelLexer.class);
    }
}
