# fs-kernel-service-kit

The parts every module service shares, once: strict command arguments (`args`), refusals of the form source (`refusal`), change
values (`change`), the change feed of a store (`feed`) and the table of the forms a module draws (`forms`). What differs per module (refused argument paths with their reason, the
longest id, the record and the scopes of a change) is passed in by the module. Store errors, rights and commands stay in the module.

Pattern: Facade (declarations). Written with the help of Claude (Anthropic).

Auf Deutsch: die Teile, die jeder module-Dienst braucht, einmal: strenge Befehlsargumente, Ablehnungen der Formularquelle,
Änderungswerte, der Änderungs-feed eines Speichers und die Tabelle der Forms, die ein module liefert.
