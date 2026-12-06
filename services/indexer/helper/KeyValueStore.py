# encoding: utf-8
from sqlalchemy import select, update, insert

from dbsession import session_maker
from models.Variable import KeyValueModel


def get(key):
    with session_maker() as s:
        result = s.execute(select(KeyValueModel.value).where(KeyValueModel.key == key))
        return result.scalar()


def set(key, value, session=None):
    """
    Store a value. With ``session`` the write joins the caller's transaction and is
    committed (or rolled back) together with it; without one it commits on its own.
    """
    if session is not None:
        return _set(session, key, value)

    with session_maker() as s:
        _set(s, key, value)
        s.commit()
        return True


def _set(s, key, value):
    result = s.execute(update(KeyValueModel)
                       .where(KeyValueModel.key == key)
                       .values(value=value))

    if result.rowcount != 1:
        s.execute(insert(KeyValueModel).values(key=key, value=value))

    return True
