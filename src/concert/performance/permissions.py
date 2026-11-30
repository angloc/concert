"""Resolve vocal compromise permissions in order of authority."""

from dataclasses import dataclass, field


@dataclass
class Permissions:
    """The declarations and emphasis marks that govern one phrase."""

    accent: dict[str, str] = field(default_factory=dict)
    singer: dict[str, str] = field(default_factory=dict)
    performance: dict[str, str] = field(default_factory=dict)
    phrase: dict[str, str] = field(default_factory=dict)
    words: dict[int, dict] = field(default_factory=dict)

    def validate(self, rules: set[str]) -> None:
        """Reject unknown compromise ids and invalid permission settings."""
        maps = [self.accent, self.singer, self.performance, self.phrase]
        maps.extend(word.get("permissions", {}) for word in self.words.values())
        for declarations in maps:
            for name, setting in declarations.items():
                if name not in rules:
                    raise ValueError(f"Unknown vocal compromise: {name!r}")
                if setting not in ("forbidden", "permitted", "mandated"):
                    raise ValueError(f"Invalid permission for {name!r}: {setting!r}")

    def emphasised(self, words: set[int]) -> set[int]:
        """Return the affected words marked for contrastive emphasis."""
        return {word for word in words if self.words.get(word, {}).get("emphasis")}

    def resolve(self, rule: str, words: set[int]) -> tuple[str, str]:
        """Return the governing source and setting for the affected words."""
        for source, declarations in (("accent", self.accent), ("singer", self.singer)):
            if rule in declarations:
                return source, declarations[rule]

        decisions = []
        for word in sorted(words):
            declarations = self.words.get(word, {}).get("permissions", {})
            for source, layer in (
                ("performance word", declarations),
                ("performance phrase", self.phrase),
                ("performance", self.performance),
            ):
                if rule in layer:
                    decisions.append((source, layer[rule]))
                    break
        for setting in ("forbidden", "mandated", "permitted"):
            for decision in decisions:
                if decision[1] == setting:
                    return decision
        return "catalogue", "permitted"
