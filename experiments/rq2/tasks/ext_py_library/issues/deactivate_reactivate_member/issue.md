Add two methods to `Library` in library.py:
- `deactivate_member(self, member_id: str) -> None`: raises `MemberNotFoundError` if unknown, otherwise sets the member's `active` attribute to `False`.
- `reactivate_member(self, member_id: str) -> None`: raises `MemberNotFoundError` if unknown, otherwise sets the member's `active` attribute to `True`.
No other behavior should change (checkout already rejects inactive members with `MemberInactiveError`).
