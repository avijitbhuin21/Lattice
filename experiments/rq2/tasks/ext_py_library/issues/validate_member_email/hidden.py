import pytest

from library import Library


def test_valid_emails_are_accepted():
    lib = Library()
    for member_id, email in [
        ('m1', 'ada@example.com'),
        ('m2', 'bob.smith@mail.co.uk'),
        ('m3', 'a@b.c'),
    ]:
        member = lib.register_member(member_id, 'Name', email)
        assert member.email == email


@pytest.mark.parametrize(
    'email',
    ['ada', 'ada@', '@example.com', 'ada@example', 'ada example.com', 'ada@exa mple.com'],
)
def test_invalid_emails_are_rejected(email):
    lib = Library()
    with pytest.raises(ValueError, match='invalid email'):
        lib.register_member('m1', 'Ada', email)


def test_invalid_email_message_names_the_email():
    lib = Library()
    with pytest.raises(ValueError) as excinfo:
        lib.register_member('m1', 'Ada', 'not-an-email')
    assert 'not-an-email' in str(excinfo.value)
