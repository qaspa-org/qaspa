#!/usr/bin/env python3
"""The one PostgreSQL connection module of the services bundle (upgrade plan §6).

- Parsing is libpq's own (`PQconninfoParse` through ctypes): there is no URL parser here.
- In-process connections use `PQconnectdbParams`: the database URL as given, optionally with a second `dbname` that
  replaces only the database.
- Client programs (`psql`, `pg_dump`, `pg_restore`) get the connection through the environment variables libpq maps
  to each field, never through argv: `pgconn.py exec -- psql ...` reads the URL from an environment variable and
  executes the client. A field that has no environment variable (for example `sslpassword`) cannot reach a client,
  so `exec` refuses instead of dropping it. Inherited destination defaults omitted by the connection string
  are refused consistently for clients and in-process sessions.
- `redact` is the one redaction of printed text: URL userinfo (user name included), the values of `password`, `sslpassword`,
  `passfile`, `sslkey` and `sslcert` (libpq's single-quoted values included), and every secret value of the
  connection strings given to it.

  pgconn.py exec [--url-env NAME] [--dbname NAME] -- PROGRAM [ARG...]

NAME defaults to DATABASE_URL. Exit 2 when the URL is missing or cannot be passed to a client; otherwise the program's.
"""
import argparse
import ctypes
import ctypes.util
import os
import re
import sys
from collections import namedtuple

# The libpq fields that print a path or a secret; libpq marks the secret ones with dispchar "*".
SECRET_KEYS = ("password", "sslpassword")
PATH_KEYS = ("passfile", "sslkey", "sslcert")
MASK = "***"
PGRES_COMMAND_OK, PGRES_TUPLES_OK, CONNECTION_OK = 1, 2, 0

Field = namedtuple("Field", "keyword envvar value secret")


class Refused(Exception):
    """A connection string this module will not use, with a message that holds no secret."""


class _Option(ctypes.Structure):
    _fields_ = [("keyword", ctypes.c_char_p), ("envvar", ctypes.c_char_p), ("compiled", ctypes.c_char_p),
                ("val", ctypes.c_char_p), ("label", ctypes.c_char_p), ("dispchar", ctypes.c_char_p),
                ("dispsize", ctypes.c_int)]


_LIB = None


def libpq():
    """libpq, loaded on first use; Refused when it is not installed."""
    global _LIB
    if _LIB is None:
        name = ctypes.util.find_library("pq") or "libpq.so.5"
        try:
            lib = ctypes.CDLL(name)
        except OSError:
            raise Refused("libpq (the PostgreSQL client library) is not installed") from None
        lib.PQconninfoParse.restype = ctypes.POINTER(_Option)
        lib.PQconninfoParse.argtypes = [ctypes.c_char_p, ctypes.POINTER(ctypes.c_void_p)]
        lib.PQconninfoFree.argtypes = [ctypes.POINTER(_Option)]
        lib.PQfreemem.argtypes = [ctypes.c_void_p]
        lib.PQconnectdbParams.restype = ctypes.c_void_p
        lib.PQconnectdbParams.argtypes = [ctypes.POINTER(ctypes.c_char_p), ctypes.POINTER(ctypes.c_char_p), ctypes.c_int]
        lib.PQstatus.argtypes = [ctypes.c_void_p]
        lib.PQerrorMessage.restype = ctypes.c_char_p
        lib.PQerrorMessage.argtypes = [ctypes.c_void_p]
        lib.PQfinish.argtypes = [ctypes.c_void_p]
        lib.PQexecParams.restype = ctypes.c_void_p
        lib.PQexecParams.argtypes = [ctypes.c_void_p, ctypes.c_char_p, ctypes.c_int, ctypes.c_void_p,
                                     ctypes.POINTER(ctypes.c_char_p), ctypes.c_void_p, ctypes.c_void_p, ctypes.c_int]
        lib.PQresultStatus.argtypes = [ctypes.c_void_p]
        lib.PQresultErrorMessage.restype = ctypes.c_char_p
        lib.PQresultErrorMessage.argtypes = [ctypes.c_void_p]
        lib.PQresultErrorField.restype = ctypes.c_char_p
        lib.PQresultErrorField.argtypes = [ctypes.c_void_p, ctypes.c_int]
        lib.PQntuples.argtypes = lib.PQnfields.argtypes = [ctypes.c_void_p]
        lib.PQgetisnull.argtypes = lib.PQgetvalue.argtypes = [ctypes.c_void_p, ctypes.c_int, ctypes.c_int]
        lib.PQgetvalue.restype = ctypes.c_char_p
        lib.PQclear.argtypes = [ctypes.c_void_p]
        _LIB = lib
    return _LIB


def keywords():
    """Every connection field name this libpq knows."""
    lib = libpq()
    lib.PQconndefaults.restype = ctypes.POINTER(_Option)
    options = lib.PQconndefaults()
    try:
        names, i = set(), 0
        while options and options[i].keyword:
            names.add(options[i].keyword.decode())
            i += 1
        return names
    finally:
        if options:
            lib.PQconninfoFree(options)


def fields(conninfo):
    """The fields the connection string sets, as libpq parses it (URL or key=value form)."""
    lib = libpq()
    error = ctypes.c_void_p()
    options = lib.PQconninfoParse(conninfo.encode(), ctypes.byref(error))
    if not options:
        detail = ctypes.cast(error, ctypes.c_char_p).value.decode(errors="replace").strip() if error.value else ""
        if error.value:
            lib.PQfreemem(error)
        # libpq may quote a piece of a value here ('invalid percent-encoded token: "..."'); the string did not parse,
        # so its values are not known: every quoted token that is not a libpq keyword is masked
        known = keywords()
        detail = re.sub(r'"([^"]*)"', lambda m: m[0] if m[1] in known else f'"{MASK}"', detail)
        raise Refused(f"the database URL is not a valid libpq connection string: {redact(detail)}")
    try:
        found, i = {}, 0
        while options[i].keyword:
            option = options[i]
            if option.val is not None:
                keyword = option.keyword.decode()
                found[keyword] = Field(keyword, option.envvar.decode() if option.envvar else None,
                                       option.val.decode(), (option.dispchar or b"") == b"*")
            i += 1
        return found
    finally:
        lib.PQconninfoFree(options)


def validate_destination_environment(parsed, base=None):
    """Refuse hidden libpq destinations instead of checking one server and contacting another.

    Explicit connection-string fields win over their environment defaults. Service definitions can
    supply several destination fields, so an inherited service is refused unless explicitly selected.
    """
    env = os.environ if base is None else base
    inherited = [name for key, name in (("host", "PGHOST"), ("hostaddr", "PGHOSTADDR"),
                                        ("port", "PGPORT"), ("service", "PGSERVICE"))
                 if env.get(name) and not (key in parsed and parsed[key].value)]
    if inherited:
        raise Refused("inherited " + ", ".join(inherited) +
                      " can change the database destination; put the destination in the connection string or unset them")


def child_env(conninfo, base=None, dbname=None):
    """The environment for a client program: `base` (default os.environ) with every field of the connection string in
    its libpq environment variable, so the client connects exactly as it would with the string in argv. `dbname`
    replaces only the database. Refused for hidden inherited destinations or a field without an environment variable."""
    env = dict(os.environ if base is None else base)
    parsed = fields(conninfo)
    validate_destination_environment(parsed, env)
    orphans = sorted(f.keyword for f in parsed.values() if f.envvar is None)
    if orphans:
        raise Refused(f"the database URL sets {', '.join(orphans)}, which libpq cannot take from the environment; "
                      "a client program could not use it")
    for field in parsed.values():
        env[field.envvar] = field.value
    if dbname is not None:
        env["PGDATABASE"] = dbname
    return env


def _secrets(conninfos):
    values = set()
    for conninfo in conninfos:
        if not conninfo:
            continue
        try:
            parsed = fields(conninfo)
        except Refused:
            continue  # the patterns below still mask what an unparseable string shows
        values.update(f.value for f in parsed.values() if f.value and (f.secret or f.keyword in PATH_KEYS))
    return sorted(values, key=len, reverse=True)


_KEY_VALUE = re.compile(r"(?i)(?<![\w])(" + "|".join(SECRET_KEYS + PATH_KEYS) + r")(\s*=\s*)")
# the whole userinfo, the user name too (doctor plan §5; the shared doctor.v1 redaction vectors)
_USERINFO = re.compile(r"(://)[^/?#@\s\"']+(@)")


def _mask_values(text):
    """Masks each `key = value` of a secret or path key: a libpq single-quoted value (with \\' and \\\\ escapes; an
    unterminated one to the end) or a plain value up to a space, `&`, `#` or a quote (URL query parameters too)."""
    out, pos, size = [], 0, len(text)
    while (match := _KEY_VALUE.search(text, pos)) is not None:
        start = end = match.end()
        out.append(text[pos:start])
        if text.startswith("'", start):
            end, escaped = start + 1, False
            while end < size:
                c = text[end]
                end += 1
                if c == "'" and not escaped:
                    break
                escaped = c == "\\" and not escaped
        else:
            while end < size and not (text[end].isspace() or text[end] in "&#\"'"):
                end += 1
        if end > start:
            out.append(MASK)
        pos = end
    out.append(text[pos:])
    return "".join(out)


def redact(text, *conninfos):
    """Text safe to print: the patterns above, and every secret or path value of the given connection strings
    wherever it appears."""
    if not text:
        return text
    for value in _secrets(conninfos):
        text = text.replace(value, MASK)
    text = _USERINFO.sub(lambda m: m[1] + MASK + m[2], text)
    return _mask_values(text)


class Connection:
    """One libpq session; text in, text out. Errors are Refused with the server's message, redacted."""

    def __init__(self, conninfo, dbname=None, connect_timeout=5):
        validate_destination_environment(fields(conninfo))
        self._lib, self._conninfo = libpq(), conninfo
        # Later entries win: a connect_timeout in the URL overrides the default, the second dbname only the database.
        pairs = [("connect_timeout", str(connect_timeout)), ("dbname", conninfo)]
        if dbname is not None:
            pairs.append(("dbname", dbname))
        keys = (ctypes.c_char_p * (len(pairs) + 1))(*[k.encode() for k, _ in pairs], None)
        values = (ctypes.c_char_p * (len(pairs) + 1))(*[v.encode() for _, v in pairs], None)
        self._conn = self._lib.PQconnectdbParams(keys, values, 1)
        if not self._conn or self._lib.PQstatus(self._conn) != CONNECTION_OK:
            message = self._lib.PQerrorMessage(self._conn).decode(errors="replace") if self._conn else "out of memory"
            self.close()
            raise Refused(f"cannot connect: {redact(message.strip(), conninfo)}")

    def query(self, sql, params=()):
        """Rows as tuples of str or None. Refused on any error, with its SQLSTATE in `.sqlstate`."""
        encoded = [None if p is None else str(p).encode() for p in params]
        array = (ctypes.c_char_p * max(len(encoded), 1))(*encoded)
        result = self._lib.PQexecParams(self._conn, sql.encode(), len(encoded), None, array, None, None, 0)
        try:
            status = self._lib.PQresultStatus(result) if result else -1
            if status not in (PGRES_COMMAND_OK, PGRES_TUPLES_OK):
                message = (self._lib.PQresultErrorMessage(result) if result else self._lib.PQerrorMessage(self._conn))
                error = Refused(redact((message or b"").decode(errors="replace").strip(), self._conninfo))
                code = self._lib.PQresultErrorField(result, ord("C")) if result else None
                error.sqlstate = code.decode() if code else None
                raise error
            rows, cols = self._lib.PQntuples(result), self._lib.PQnfields(result)
            return [tuple(None if self._lib.PQgetisnull(result, r, c) else self._lib.PQgetvalue(result, r, c).decode()
                          for c in range(cols)) for r in range(rows)]
        finally:
            if result:
                self._lib.PQclear(result)

    def close(self):
        if getattr(self, "_conn", None):
            self._lib.PQfinish(self._conn)
            self._conn = None

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.close()


def main(argv=None):
    parser = argparse.ArgumentParser(prog="pgconn.py", description=__doc__.split("\n\n")[0])
    sub = parser.add_subparsers(dest="command", required=True)
    run = sub.add_parser("exec", help="run a PostgreSQL client with the connection in its environment")
    run.add_argument("--url-env", default="DATABASE_URL", help="environment variable that holds the URL")
    run.add_argument("--dbname", help="connect to this database instead of the URL's")
    run.add_argument("program", nargs=argparse.REMAINDER, help="-- PROGRAM [ARG...]")
    name = sub.add_parser("dbname", help="print the database the URL names as libpq reads it (empty if none)")
    name.add_argument("--url-env", default="DATABASE_URL", help="environment variable that holds the URL")
    args = parser.parse_args(argv)
    program = [] if args.command == "dbname" else args.program[1:] if args.program[:1] == ["--"] else args.program
    if args.command == "exec" and not program:
        parser.error("no program given")
    url = os.environ.get(args.url_env, "")
    if not url:
        print(f"pgconn: {args.url_env} is not set", file=sys.stderr)
        return 2
    if args.command == "dbname":
        try:
            field = fields(url).get("dbname")
        except Refused as refused:
            print(f"pgconn: {refused}", file=sys.stderr)
            return 2
        print(field.value if field else "")
        return 0
    try:
        env = child_env(url, dbname=args.dbname)
    except Refused as refused:
        print(f"pgconn: {refused}", file=sys.stderr)
        return 2
    # The URL itself stays out of the client's environment (under any name, e.g. SQL_URI): libpq's variables suffice.
    for name in [k for k, v in env.items() if v == url]:
        del env[name]
    try:
        os.execvpe(program[0], program, env)
    except OSError as e:
        print(f"pgconn: cannot run {program[0]}: {e.strerror}", file=sys.stderr)
        return 127


if __name__ == "__main__":
    sys.exit(main())
