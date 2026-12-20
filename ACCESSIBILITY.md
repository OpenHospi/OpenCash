<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Accessibility

OpenCash is bookkeeping for verenigingen, and the people who keep those books
change every year. A new penningmeester, a member with a declaratie or a member of
the kascommissie should be able to do the work whether they use a mouse, a
keyboard, a screen reader, voice control, a magnifier or a phone. The same
holds for the people who build OpenCash.

This document says what OpenCash aims for, what contributors check, how to
report a barrier and what happens after you do.

OpenCash runs the public site at <https://opencash.nl> and the application
at <https://app.opencash.nl> for the penningmeester (booking, kostenplaatsen and begroting, bank
statements, documents, reports, users and roles). Every screen is built to the
rules below and checked by the automated tests this document describes. No
evaluation by a person outside the project has been done.

## Priorities

OpenCash aims for **WCAG 2.2 level AA**. That is a target the work is held
to, not a claim that OpenCash meets it: no evaluation has been done. When
one is, this section will name its scope, date, method and evaluator.

The areas that matter most for bookkeeping work:

- **Keyboard:** every task, from posting a journal entry to closing a
  financial year, can be done without a mouse, with a focus outline you can
  always see.
- **Screen readers:** every field has a label, tables of entries have real
  column headers, and the result of an action ("Journaalpost geboekt") is
  read out.
- **Meaning without colour:** a negative amount, a kostenplaats over budget or
  a failed import shows a sign, an icon and text as well as a colour.
- **Zoom and small screens:** pages reflow at 320 pixels wide; a wide ledger
  table scrolls in its own area while the rest of the page stays put.
- **Plain language:** the interface is in Dutch and English, uses the terms
  a penningmeester uses, tells a screen reader which language a page is in,
  and an error message says what to fix.
- **Light and dark:** both themes meet the same contrast targets.

## Contributor expectations

Every change to the interface (`resources/`) follows the accessibility rules
in [`.claude/rules/inertia-react-ui.md`](.claude/rules/inertia-react-ui.md).
In short:

- Use native HTML elements before ARIA; every control has a visible label.
- Text contrast at least 4.5:1, controls and focus outlines at least 3:1,
  click and tap targets at least 24 by 24 pixels. Colours come from
  [`assets/brand/tokens.css`](assets/brand/tokens.css): white on cobalt is
  7.3:1, ink on coral 6.6:1, and the dark theme's text pairs 6.2:1 or more.
  Coral on white is 2.8:1, so coral is a fill only and never the only thing
  that marks a control or carries meaning.
- Errors are tied to their field and announced.
- Every page gets an automated axe check for WCAG 2.2 A and AA in the
  end-to-end suite. A violation is fixed, never excluded from the check.

The end-to-end suite (`tests/e2e/`, Playwright) runs every journey in the
light and the dark theme and scans each screen it reaches with axe. The
public pages are also scanned at 1440 and 390 pixels wide and checked for
reflow at 320 pixels.

A pull request that changes the interface says in its description how it was
checked: with the keyboard alone, and with a screen reader where it changes
forms, tables or announcements.

## Reporting accessibility issues

Open an issue with the
[Accessibility barrier form](https://github.com/OpenHospi/OpenCash/issues/new?template=accessibility.yml).
You may write in Dutch or English. Only two questions are required: what you
were trying to do and what got in the way. It helps if you add the page, your
browser and device, and any assistive technology you use. A screenshot or
recording is welcome but never required, and you never need to tell us about
a disability.

No GitHub account? E-mail <support@opencash.nl>, in Dutch or English, with
the same two answers. The maintainer files your report as an issue with the
Accessibility barrier form, without your name or e-mail address, and answers
you by e-mail.

Do not include real member names, amounts tied to a person, IBANs or
passwords; blur them in a screenshot.

### Severity

The maintainer sets the severity when triaging the report, as the issue's
`Priority` field. You do not need to pick one.

| Priority | When | Example |
|---|---|---|
| Urgent | You cannot finish a core task at all, and there is no workaround. | A screen reader user cannot submit a declaratie because the submit button has no name. |
| High | You can finish the task only with help or a workaround. | The date picker cannot be used by keyboard, but the date can be typed. |
| Medium | You can finish the task, but it is hard, slow or confusing. | The focus jumps to the top of the page after saving a row. |
| Low | A small barrier that does not slow the task down much. | A decorative icon is read out by the screen reader. |

### How we respond

OpenCash has one maintainer, who works on it as a volunteer, so these are
the commitments that can be kept:

- The maintainer answers a new report within **one week**, confirms or asks
  about it, and sets its severity.
- An **Urgent** or **High** barrier goes into the release being worked on and
  is fixed before that release ships. The issue says so, and names a
  workaround when one exists.
- **Medium** and **Low** barriers are planned like other work; the issue
  shows which release they are in.
- When a fix is ready, the reporter is asked to try it if they want to.

## Ownership and maintenance

The maintainer named in [MAINTAINERS.md](MAINTAINERS.md) is responsible for
accessibility: triaging reports, keeping the rules above in force in review,
and keeping this document current. It is reviewed when a release changes the
interface. When maintainership changes, this responsibility moves with it.

## Supported environments

Each release is tested automatically in Chromium (Playwright's Desktop Chrome
profile), in the light and the dark theme, with axe for WCAG 2.2 A and AA. The
plan is to also test each release by hand with:

- the current versions of Firefox, Chrome, Edge and Safari on desktop, and
  Safari on iOS and Chrome on Android;
- keyboard only;
- NVDA with Firefox on Windows, VoiceOver with Safari on macOS and iOS, and
  TalkBack with Chrome on Android;
- browser zoom at 200 % and 400 %.

This section will list what was tested by hand, with versions, once it has
been.

## Known limitations

None documented yet. That does not mean OpenCash has no barriers: the
automated checks find only part of them, and no evaluation by hand has been
done.
Open barriers are listed under the
[`accessibility` label](https://github.com/OpenHospi/OpenCash/issues?q=is%3Aissue+is%3Aopen+label%3Aaccessibility).

## Feedback and improvements

To suggest a change to this document or to how OpenCash works on
accessibility, open an issue with the
[Task form](https://github.com/OpenHospi/OpenCash/issues/new?template=task.yml)
or a pull request that edits this file. A barrier you run into belongs in the
[Accessibility barrier form](https://github.com/OpenHospi/OpenCash/issues/new?template=accessibility.yml)
instead.
