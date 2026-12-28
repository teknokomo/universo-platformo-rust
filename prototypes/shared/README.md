# Shared benchmark inputs

`benchmark-items.jsonl` is a deterministic, generated 10,000-record fixture used by both isolated prototypes. Generate it with `python3 prototypes/shared/generate_fixture.py`. Do not change only one candidate's data or benchmark scenario.

The fixture represents synthetic records only; it is not catalogue data. The prototype's selected file names are transient UI state and do not implement production media ownership or persistence.
