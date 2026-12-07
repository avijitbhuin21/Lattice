"""Accounts and their transaction history."""


class Ledger:
    def __init__(self):
        self._balances: dict[str, int] = {}
        self._history: dict[str, list[tuple[str, int]]] = {}

    def open(self, name: str) -> None:
        if name in self._balances:
            raise ValueError(f"account {name} exists")
        self._balances[name] = 0
        self._history[name] = []

    def close(self, name: str) -> None:
        if self._balances[name] != 0:
            raise ValueError("balance not zero")
        del self._balances[name]
        del self._history[name]

    def deposit(self, name: str, cents: int) -> None:
        if cents <= 0:
            raise ValueError("amount must be positive")
        self._balances[name] += cents
        self._history[name].append(("deposit", cents))

    def withdraw(self, name: str, cents: int) -> None:
        if cents <= 0:
            raise ValueError("amount must be positive")
        if cents > self._balances[name]:
            raise ValueError("insufficient funds")
        self._balances[name] -= cents
        self._history[name].append(("withdraw", cents))

    def balance(self, name: str) -> int:
        return self._balances[name]

    def history(self, name: str) -> list[tuple[str, int]]:
        return list(self._history[name])

    def names(self) -> list[str]:
        return sorted(self._balances)
