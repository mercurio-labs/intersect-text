//! Hidden references use the unqualified rule scope and resolve before validation.
use super::*;
use grammar::SourceAdmissionFailure;

impl Engine<'_> {
    fn hidden_binding(&self, target: &Located<String>) -> Result<RuleBinding> {
        let qualified = target.value.contains("::");
        if !qualified && let Some(declaration) = self.binding(&target.value) {
            return Ok(declaration);
        }
        let message = if self.explicit_parser_calls {
            let name = target.value.replace("::", ".");
            format!("Couldn't resolve reference to AbstractRule '{name}'.")
        } else if qualified {
            "Qualified hidden terminal references are unresolved".into()
        } else {
            "Unresolved hidden terminal declaration".into()
        };
        Err(self.at(target, message))
    }

    pub(super) fn collect_hidden_policy(
        &self,
        policy: &[Located<String>],
        linking: &mut Vec<Diagnostic>,
        validation: &mut Vec<Diagnostic>,
    ) {
        let mut seen = BTreeSet::new();
        for target in policy {
            let declaration = match self.hidden_binding(target) {
                Ok(declaration) => declaration,
                Err(error) => {
                    linking.push(error);
                    continue;
                }
            };
            if !seen.insert(target.value.as_str()) {
                linking.push(self.at(
                    target,
                    format!(
                        "Too many matches for reference to '{}'. Feature hiddenTokens can only hold -1 references but found 1 candidate",
                        target.value
                    ),
                ));
                continue;
            }
            let message = match declaration.kind {
                RuleKind::Terminal => continue,
                RuleKind::TerminalFragment => "Cannot use terminal fragments as hidden tokens.",
                _ => "Only terminal rules may be used as hidden tokens.",
            };
            // Validation addresses entries by the index in the resolved list.
            let location = &policy[seen.len() - 1];
            validation.push(self.at(location, message));
        }
    }

    pub(super) fn check_hidden_policy(
        &self,
        reject_duplicates: bool,
    ) -> std::result::Result<(), SourceAdmissionFailure> {
        let policies = self.syntax.hidden.iter().chain(
            self.syntax
                .rules
                .iter()
                .filter_map(|rule| rule.value.hidden.as_ref()),
        );
        if !reject_duplicates {
            for target in policies.flatten() {
                if self.hidden_binding(target)?.kind != RuleKind::Terminal {
                    return Err(self
                        .at(
                            target,
                            "Hidden tokens require non-fragment terminal declarations",
                        )
                        .into());
                }
            }
            return Ok(());
        }
        let mut linking = Vec::new();
        let mut validation = Vec::new();
        for policy in policies {
            self.collect_hidden_policy(policy, &mut linking, &mut validation);
        }
        let mut errors = linking.into_iter().chain(validation);
        match errors.next() {
            Some(first) => Err(SourceAdmissionFailure::with_related(
                first,
                errors.collect(),
            )),
            None => Ok(()),
        }
    }
}
