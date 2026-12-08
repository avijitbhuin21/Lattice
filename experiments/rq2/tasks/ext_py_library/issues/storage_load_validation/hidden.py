import pytest

from storage import StorageError, load_state

HEADER = 'type,isbn,title,author,copies,member_id,name,email,loan_id,checkout_date,due_date,return_date'


def padded(*cells):
    '''Pad a row out to the 12 fields of the state file format.'''
    return ','.join(list(cells) + [''] * (12 - len(cells)))


def write(tmp_path, rows):
    path = tmp_path / 'library.csv'
    path.write_text('\n'.join([HEADER, *rows]) + '\n', encoding='utf-8')
    return path


def test_unknown_record_type(tmp_path):
    path = write(tmp_path, [padded('widget', 'x', 't', 'a', '1')])
    with pytest.raises(StorageError, match='line 2'):
        load_state(path)


def test_unparseable_date(tmp_path):
    row = padded('loan', 'b1', '', '', '', 'm1', '', '', '1', '2024-13-01', '2024-01-15', '')
    path = write(tmp_path, [row])
    with pytest.raises(StorageError, match='line 2'):
        load_state(path)


def test_unparseable_copies(tmp_path):
    path = write(tmp_path, [padded('book', 'b1', 'Title', 'Author', 'many')])
    with pytest.raises(StorageError, match='line 2'):
        load_state(path)


def test_row_with_missing_fields(tmp_path):
    path = write(tmp_path, ['book,b1,Title,Author'])
    with pytest.raises(StorageError, match='line 2'):
        load_state(path)


def test_valid_file_still_loads(tmp_path):
    path = write(tmp_path, [padded('book', 'b1', 'Title', 'Author', '2')])
    lib = load_state(path)
    assert lib.books['b1'].copies == 2
