# VF26: name this computer again from the app

On a computer that takes an assistant from another one, *Your other computers* joins and names this computer in one
step. When the join works and saving the name fails, the card shows a sentence that ends in a terminal command, and the
form stays: *Join* again only answers "This computer is already linked to your other computers." The app can already
call `radio_name`, and no screen does.

## The engine (`builder/api`)

- `dto::Joined` says that this computer is linked, whether or not its name was saved:
  - `fleet: Option<String>`: the fleet just joined, null when this computer was linked already;
  - `computer_name: String`: the name asked for, as today;
  - `unnamed: Option<String>`: why that name isn't saved, one sentence; null once it is.
- `pairing::join_with` answers `Ok` in two cases that were failures:
  - Radio joined and refused the name: `unnamed` is `This computer joined, but Voice couldn't save its name: <the
    error's sentence, no doubled full stop>.`, with no command in it;
  - Radio refused the join with `already in a fleet`: `fleet` is null, `unnamed` is `text::ALREADY_LINKED`. Nothing is
    signed: Voice never renames a linked computer unasked.
- Every other refusal stays a `Failure`, word for word. What is sent to Radio does not change.
- Regenerate `Joined.ts` with the crate's tests.

## The command line (`builder/cli`)

`voice radio join` prints and exits exactly as before: exit 1 with the two sentences, the first followed by
` Try again with: voice radio name "<name>"`. One function, `joined_line`, makes the line or the error.

## The card (`OtherComputers.vue`), on a member computer

- Once `radioJoin` answers, this computer is linked: the join form and its code go away, and the card offers the name field
  (label and hint as now, filled with the name asked for) and **Save the name**. That holds after a clean join too.
- `unnamed`, when there is one, shows in the card's warning. Otherwise the green line is `This computer joined as <name>.`
- *Save the name* sends the trimmed name to `radioName`. On success the green line is `This computer is now called
  <name>.`; on a failure the warning shows its sentence, or `Voice couldn't save that name. Try again.`, and the field stays.
- It is off while anything runs and while the field is blank, and locks every control as the other actions do. The guard is in
  the function too, not only on the button. A computer that isn't linked, and the building computer, never reach it.
- *Change it* (the VPN address) never replaces the name in the field once this computer is linked.

## Checks

Tests first. A mutation for each claim. `ci-local.sh --tier touched`. Verifier: no (no new input
path; `radio_name` checks the name). Update the line in `.ai/DECISIONS.md` that says only `voice radio name` can try again.
Owed: a look at the card in the app, light and dark, after a join whose name failed.
