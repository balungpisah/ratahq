#!/usr/bin/env python3
"""Exercise the read-only upgrade query on synthetic rows in disposable PostgreSQL."""
import importlib.util
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
SPEC = importlib.util.spec_from_file_location("benchmark", HERE / "benchmark-concurrency.py")
BENCH = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(BENCH)
QUERY = (HERE / "snapshot-capacity-preflight.sql").read_text()


def main():
    with BENCH.postgres() as (container, _):
        def execute(statement):
            return BENCH.sql(container, "postgres", statement)

        execute("CREATE TABLE service_snapshots (snapshot_bytes bytea NOT NULL);")

        def measure():
            return json.loads(execute(QUERY))

        def assert_refusals(expected):
            result = measure()
            actual = {key: value for key, value in result.items() if key.endswith("refusals") and value}
            assert actual == expected, (actual, expected)
            return result

        assert assert_refusals({})["snapshot_rows"] == 0
        empty = {name: {"snapshot": ""} for name in ("identity", "registry")}
        empty.update(format_version=10, client_authority="", owner_grants="")
        wire = json.dumps(empty)
        for size, expected in (
            (4194304, {}),
            (4194305, {"ordinary_write_capacity_refusals": 1}),
            (6288381, {"ordinary_write_capacity_refusals": 1}),
            (6288382, {"ordinary_write_capacity_refusals": 1, "authority_limit_refusals": 1}),
        ):
            # Generate large synthetic values on the server; no protected state is read.
            execute(f"""TRUNCATE service_snapshots;
                INSERT INTO service_snapshots SELECT convert_to(jsonb_set('{wire}'::jsonb,
                    '{{identity,snapshot}}', to_jsonb(replace(encode(decode(repeat('00', {size}),
                    'hex'), 'base64'), E'\\n', '')))::text, 'UTF8');""")
            result = assert_refusals(expected)
            assert result["largest_authority_bytes"] == size
            print(f"authority boundary {size}: passed")

        # A full owner-grant component must not consume the ordinary authority budget.
        # The owner component below is a byte-size-only fixture, not restore-valid authority.
        compact = lambda value: json.dumps(value, separators=(",", ":"))
        client = compact({"version": 12})
        owner_shape = lambda recipient: compact({
            "version": 1,
            "grants": {"grant": {"recipient": recipient}},
            "consent_revisions": {},
        })
        framing = len(owner_shape(""))
        owner_template = owner_shape("PAD")
        for ordinary_bytes, grant_bytes, expected in (
            (4194304, 1048576, {}),
            (4194305, 1048576, {"ordinary_write_capacity_refusals": 1}),
            (4194304, 1048577, {"owner_grant_partition_refusals": 1}),
        ):
            execute(f"""TRUNCATE service_snapshots;
                WITH payload AS (
                    SELECT replace('{owner_template}', 'PAD',
                        repeat('r', {grant_bytes - framing})) AS owner
                )
                INSERT INTO service_snapshots
                SELECT convert_to(jsonb_set(jsonb_set(jsonb_set('{wire}'::jsonb,
                    '{{identity,snapshot}}', to_jsonb(replace(encode(
                        decode(repeat('00', {ordinary_bytes - len(client)}), 'hex'),
                        'base64'), E'\\n', ''))),
                    '{{client_authority}}', to_jsonb(replace(encode(
                        convert_to('{client}', 'UTF8'), 'base64'), E'\\n', ''))),
                    '{{owner_grants}}', to_jsonb(replace(encode(
                        convert_to(owner, 'UTF8'), 'base64'), E'\\n', '')))::text, 'UTF8')
                FROM payload;""")
            result = assert_refusals(expected)
            assert result["largest_ordinary_authority_bytes"] == ordinary_bytes
            assert result["largest_grant_partition_bytes"] == grant_bytes
            print(f"separate budgets ordinary={ordinary_bytes}, grants={grant_bytes}: passed")

        # Invalid JSON above the encoded cap must never be parsed.
        execute("TRUNCATE service_snapshots; INSERT INTO service_snapshots SELECT decode(repeat('00', 8388609), 'hex');")
        assert_refusals({"encoded_limit_refusals": 1})
        def variant(**changes):
            value = dict(empty)
            for key, replacement in changes.items():
                if replacement is ...:
                    value.pop(key)
                else:
                    value[key] = replacement
            return json.dumps(value)
        for value in (variant(format_version=9), variant(format_version="10"),
                      variant(owner_grants=...), variant(owner_grants=None),
                      variant(client_authority=None)):
            execute(f"TRUNCATE service_snapshots; INSERT INTO service_snapshots VALUES (convert_to('{value}', 'UTF8'));")
            assert_refusals({"format_refusals": 1})
        for malformed in ('not-json', wire.replace('"snapshot": ""', '"snapshot": "%"', 1)):
            execute(f"TRUNCATE service_snapshots; INSERT INTO service_snapshots VALUES (convert_to('{malformed}', 'UTF8'));")
            try:
                measure()
            except RuntimeError:
                pass
            else:
                raise AssertionError("malformed in-budget JSON/base64 was not refused")
        # The SQL's explicit read-only transaction rejects accidental future mutations.
        execute(f"TRUNCATE service_snapshots; INSERT INTO service_snapshots VALUES (convert_to('{wire}', 'UTF8'));")
        before = assert_refusals({})
        try:
            execute(QUERY.replace("ROLLBACK;", "DELETE FROM service_snapshots; ROLLBACK;"))
        except RuntimeError:
            pass
        else:
            raise AssertionError("preflight transaction allowed writes")
        assert measure() == before
    print("SNAPSHOT_CAPACITY_PREFLIGHT_OK")


if __name__ == "__main__":
    main()
