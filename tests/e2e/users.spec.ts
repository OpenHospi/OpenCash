// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import {
    authenticator,
    invite,
    mailLogEnd,
    queuedInvitation,
    recordUnknownSignals,
    screenshot,
    signInAsPenningmeester,
    unknownTwin,
} from './session';

test('the penningmeester sees users and roles and cannot leave the vereniging without one', async ({
    page,
}, testInfo) => {
    test.setTimeout(120_000);
    const { link } = invite(testInfo);
    await authenticator(page, { transport: 'internal' });

    await page.goto(link);
    await page.getByRole('button', { name: 'Passkey aanmaken' }).click();
    await page.getByRole('button', { name: 'Downloaden' }).click();
    await page.getByRole('button', { name: 'Verder naar OpenCash' }).click();
    await page.getByRole('link', { name: 'Instellingen' }).click();

    await expect(page.getByRole('heading', { level: 2, name: 'Gebruikers en rollen' })).toBeVisible();
    const row = page.getByRole('row', { name: /Sam Proef/ });
    // The role is in the row twice: under the name for a phone, in its own column otherwise.
    await expect(row.getByText('Penningmeester').filter({ visible: true })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'gebruikers-en-rollen');

    await row.getByRole('button', { name: 'Acties voor Sam Proef' }).click();
    await page.getByRole('menuitem', { name: 'Rol intrekken' }).click();
    await expect(page.getByRole('alertdialog')).toBeVisible();
    await expectNoAxeViolations(page);
    await page.getByRole('button', { name: 'Rol intrekken' }).click();
    await expect(page.getByText('De vereniging houdt altijd minstens één penningmeester.')).toBeVisible();
    await expect(row.getByText('Penningmeester').filter({ visible: true })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'gebruikers-en-rollen-laatste-penningmeester');
});

test('the penningmeester invites the kascommissie with the date of the ALV and sends it again', async ({
    page,
}, testInfo) => {
    test.setTimeout(120_000);
    const { link } = invite(testInfo);
    await authenticator(page, { transport: 'internal' });

    await page.goto(link);
    await page.getByRole('button', { name: 'Passkey aanmaken' }).click();
    await page.getByRole('button', { name: 'Downloaden' }).click();
    await page.getByRole('button', { name: 'Verder naar OpenCash' }).click();
    await page.goto('/settings/users');

    await page.getByRole('button', { name: 'Uitnodigen' }).click();
    const dialog = page.getByRole('dialog', { name: 'Iemand uitnodigen' });
    await dialog.getByLabel('Naam').fill('Kim Kascommissie');
    await dialog.getByLabel('E-mailadres').fill('kim@example.test');
    await dialog.getByRole('combobox', { name: 'Rol' }).click();
    await page.getByRole('option', { name: 'Kascommissie' }).click();
    await expect(dialog.getByText('Benoemd door de ALV op')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'iemand-uitnodigen');
    await dialog.getByRole('button', { name: 'Uitnodigen' }).click();
    await expect(dialog.getByText('Vul de datum van de ALV in, alleen bij de kascommissie.')).toBeVisible();
    await dialog.getByRole('button', { name: 'Benoemd door de ALV op' }).click();
    await page.locator('[data-today]').getByRole('button').click();
    await dialog.getByRole('button', { name: 'Uitnodigen' }).click();
    await expect(dialog).toBeHidden();

    const row = page.getByRole('row', { name: /Kim Kascommissie/ });
    await expect(row.getByText('Uitgenodigd').filter({ visible: true })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'gebruikers-en-rollen-uitgenodigd');
    await row.getByRole('button', { name: 'Acties voor Kim Kascommissie' }).click();
    const sent = page.waitForResponse(
        (response) => response.url().endsWith('/settings/users') && response.request().method() === 'GET',
    );
    await page.getByRole('menuitem', { name: 'Uitnodiging opnieuw sturen' }).click();
    await sent;
    await expect(row.getByText('Uitgenodigd').filter({ visible: true })).toBeVisible();
});

test('a member with a passkey accepts a role by signing in afresh through the invitation', async ({
    page,
    browser,
}, testInfo) => {
    test.setTimeout(180_000);
    const { vereniging, link } = invite(testInfo);
    await authenticator(page, { transport: 'internal' });
    await page.goto(link);
    await page.getByRole('button', { name: 'Passkey aanmaken' }).click();
    await page.getByRole('button', { name: 'Downloaden' }).click();
    await page.getByRole('button', { name: 'Verder naar OpenCash' }).click();
    await page.goto('/settings/users');

    const inviteNoor = async (role: string) => {
        const since = mailLogEnd();
        await page.getByRole('button', { name: 'Uitnodigen' }).click();
        const dialog = page.getByRole('dialog', { name: 'Iemand uitnodigen' });
        await dialog.getByLabel('Naam').fill('Noor Lid');
        await dialog.getByLabel('E-mailadres').fill('noor@example.test');
        await dialog.getByRole('combobox', { name: 'Rol' }).click();
        await page.getByRole('option', { name: role }).click();
        await dialog.getByRole('button', { name: 'Uitnodigen' }).click();
        await expect(dialog).toBeHidden();
        return queuedInvitation(vereniging, since);
    };

    // Noor signs up as a member without a role, in a browser of her own.
    const noorsLink = await inviteNoor('Declaratie-indiener');
    const noor = await (await browser.newContext({ colorScheme: testInfo.project.use.colorScheme })).newPage();
    await authenticator(noor, { transport: 'internal' });
    await noor.goto(noorsLink);
    await noor.getByRole('button', { name: 'Passkey aanmaken' }).click();
    await noor.getByRole('button', { name: 'Downloaden' }).click();
    await noor.getByRole('button', { name: 'Verder naar OpenCash' }).click();
    await expect(noor.getByRole('heading', { level: 1 })).toBeVisible();

    // Invited into the bestuur, she signs in with the passkey she has, and holds the role.
    const roleLink = await inviteNoor('Bestuur');
    await noor.goto(roleLink);
    await expect(noor).toHaveURL(/\/home$/);
    await page.reload();
    const row = page.getByRole('row', { name: /Noor Lid/ });
    await expect(row.getByText('Bestuur').filter({ visible: true })).toBeVisible();
    await expect(row.getByText('Uitgenodigd')).toHaveCount(0);
    await expectNoAxeViolations(page);

    // The used link opens nothing again.
    const again = await noor.goto(roleLink);
    expect(again?.status()).toBe(410);
});

test('an invitation answered with a passkey the server no longer knows is signalled to the browser', async ({
    page,
    browser,
}, testInfo) => {
    test.setTimeout(180_000);
    const { vereniging, link } = invite(testInfo);
    await authenticator(page, { transport: 'internal' });
    await page.goto(link);
    await page.getByRole('button', { name: 'Passkey aanmaken' }).click();
    await page.getByRole('button', { name: 'Downloaden' }).click();
    await page.getByRole('button', { name: 'Verder naar OpenCash' }).click();
    await page.goto('/settings/users');

    const inviteNoor = async (role: string) => {
        const since = mailLogEnd();
        await page.getByRole('button', { name: 'Uitnodigen' }).click();
        const dialog = page.getByRole('dialog', { name: 'Iemand uitnodigen' });
        await dialog.getByLabel('Naam').fill('Noor Lid');
        await dialog.getByLabel('E-mailadres').fill('noor@example.test');
        await dialog.getByRole('combobox', { name: 'Rol' }).click();
        await page.getByRole('option', { name: role }).click();
        await dialog.getByRole('button', { name: 'Uitnodigen' }).click();
        await expect(dialog).toBeHidden();
        return queuedInvitation(vereniging, since);
    };

    const noorsLink = await inviteNoor('Declaratie-indiener');
    const noor = await (await browser.newContext({ colorScheme: testInfo.project.use.colorScheme })).newPage();
    const key = await authenticator(noor, { transport: 'internal' });
    const signals = await recordUnknownSignals(noor);
    await noor.goto(noorsLink);
    await noor.getByRole('button', { name: 'Passkey aanmaken' }).click();
    await noor.getByRole('button', { name: 'Downloaden' }).click();
    await noor.getByRole('button', { name: 'Verder naar OpenCash' }).click();
    await expect(noor.getByRole('heading', { level: 1 })).toBeVisible();

    // Noor's device now holds only a passkey of her account that OpenCash never stored; the
    // invitation into the bestuur asks for it, is refused, and the browser is told to forget it.
    const [enrolled] = await key.credentials();
    const { id: unknown, credential: stale } = unknownTwin(enrolled);
    await key.holdsOnly(stale);
    await noor.goto(await inviteNoor('Bestuur'));
    await expect(
        noor.getByRole('alert').filter({ hasText: 'OpenCash kent deze passkey niet. Kies een andere passkey.' }),
    ).toBeVisible();
    await expect.poll(signals.last).toBe(unknown);
    await expect.poll(async () => (await key.credentials()).length).toBe(0);
    await expectNoAxeViolations(noor);
    await screenshot(noor, testInfo, 'uitnodiging-passkey-onbekend');

    await page.reload();
    const row = page.getByRole('row', { name: /Noor Lid/ });
    await expect(row.getByText('Uitgenodigd').filter({ visible: true })).toBeVisible();
});

test('the penningmeester resets the lost passkey of a bestuurslid, who enrols a new one through a new invitation', async ({
    page,
    browser,
}, testInfo) => {
    test.setTimeout(180_000);
    const { vereniging, link } = invite(testInfo);
    await authenticator(page, { transport: 'internal' });
    await page.goto(link);
    await page.getByRole('button', { name: 'Passkey aanmaken' }).click();
    await page.getByRole('button', { name: 'Downloaden' }).click();
    await page.getByRole('button', { name: 'Verder naar OpenCash' }).click();
    await page.goto('/settings/users');

    const since = mailLogEnd();
    await page.getByRole('button', { name: 'Uitnodigen' }).click();
    const dialog = page.getByRole('dialog', { name: 'Iemand uitnodigen' });
    await dialog.getByLabel('Naam').fill('Noor Lid');
    await dialog.getByLabel('E-mailadres').fill('noor@example.test');
    await dialog.getByRole('combobox', { name: 'Rol' }).click();
    await page.getByRole('option', { name: 'Bestuur' }).click();
    await dialog.getByRole('button', { name: 'Uitnodigen' }).click();
    await expect(dialog).toBeHidden();
    const first = await queuedInvitation(vereniging, since);

    const enrol = async (invitation: string) => {
        const noor = await (await browser.newContext({ colorScheme: testInfo.project.use.colorScheme })).newPage();
        const key = await authenticator(noor, { transport: 'internal' });
        await noor.goto(invitation);
        await noor.getByRole('button', { name: 'Passkey aanmaken' }).click();
        await noor.getByRole('button', { name: 'Downloaden' }).click();
        await noor.getByRole('button', { name: 'Verder naar OpenCash' }).click();
        await expect(noor.getByRole('heading', { level: 1 })).toBeVisible();
        return { noor, key };
    };
    const { noor: lost, key: lostKey } = await enrol(first);

    // Noor lost the device; the penningmeester resets her passkeys. Without the device no
    // authenticator answers the sign-in page's autofill with the passkey the reset made unknown.
    await lostKey.remove();
    await page.reload();
    const row = page.getByRole('row', { name: /Noor Lid/ });
    await row.getByRole('button', { name: 'Acties voor Noor Lid' }).click();
    await page.getByRole('menuitem', { name: 'Passkeys resetten' }).click();
    await expect(page.getByRole('alertdialog', { name: 'Passkeys van Noor Lid resetten?' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'passkeys-resetten');
    const again = mailLogEnd();
    await page.getByRole('button', { name: 'Passkeys resetten' }).click();
    await expect(page.getByRole('alertdialog')).toBeHidden();
    await expect(row.getByText('Uitgenodigd').filter({ visible: true })).toBeVisible();
    await expect(row.getByText('Bestuur').filter({ visible: true })).toBeVisible();
    await expectNoAxeViolations(page);

    // The old session ends at once.
    const signIns: string[] = [];
    lost.on('request', (request) => {
        if (request.method() === 'POST' && new URL(request.url()).pathname === '/sign-in/passkey') {
            signIns.push(request.url());
        }
    });
    await lost.reload();
    await expect(lost).toHaveURL(/\/sign-in/);
    await expect(lost.getByRole('heading', { level: 1, name: 'Inloggen' })).toBeVisible();
    await lost.waitForLoadState('networkidle');
    expect(signIns).toEqual([]);

    // The new invitation enrols a new passkey on a new device, and Noor keeps her role.
    await enrol(await queuedInvitation(vereniging, again));
    await page.reload();
    await expect(row.getByText('Bestuur').filter({ visible: true })).toBeVisible();
    await expect(row.getByText('Uitgenodigd')).toHaveCount(0);
    await expectNoAxeViolations(page);
});

test("a bestuurslid proposes to reset the penningmeester's passkeys and withdraws the proposal", async ({
    page,
    browser,
}, testInfo) => {
    test.setTimeout(180_000);
    const { vereniging, link } = invite(testInfo);
    await authenticator(page, { transport: 'internal' });
    await page.goto(link);
    await page.getByRole('button', { name: 'Passkey aanmaken' }).click();
    await page.getByRole('button', { name: 'Downloaden' }).click();
    await page.getByRole('button', { name: 'Verder naar OpenCash' }).click();
    await page.goto('/settings/users');

    const since = mailLogEnd();
    await page.getByRole('button', { name: 'Uitnodigen' }).click();
    const dialog = page.getByRole('dialog', { name: 'Iemand uitnodigen' });
    await dialog.getByLabel('Naam').fill('Noor Lid');
    await dialog.getByLabel('E-mailadres').fill('noor@example.test');
    await dialog.getByRole('combobox', { name: 'Rol' }).click();
    await page.getByRole('option', { name: 'Bestuur' }).click();
    await dialog.getByRole('button', { name: 'Uitnodigen' }).click();
    await expect(dialog).toBeHidden();
    const noor = await (await browser.newContext({ colorScheme: testInfo.project.use.colorScheme })).newPage();
    await authenticator(noor, { transport: 'internal' });
    await noor.goto(await queuedInvitation(vereniging, since));
    await noor.getByRole('button', { name: 'Passkey aanmaken' }).click();
    await noor.getByRole('button', { name: 'Downloaden' }).click();
    await noor.getByRole('button', { name: 'Verder naar OpenCash' }).click();
    await expect(noor.getByRole('heading', { level: 1 })).toBeVisible();

    // Noor proposes the reset; a second bestuurslid would confirm it.
    await noor.goto('/settings/users');
    const row = noor.getByRole('row', { name: /Sam Proef/ });
    await row.getByRole('button', { name: 'Acties voor Sam Proef' }).click();
    await noor.getByRole('menuitem', { name: 'Reset van passkeys voorstellen' }).click();
    await noor.getByRole('alertdialog').getByRole('button', { name: 'Reset van passkeys voorstellen' }).click();
    await expect(noor.getByRole('alertdialog')).toBeHidden();
    await expect(row.getByText('Reset voorgesteld').filter({ visible: true })).toBeVisible();
    await expectNoAxeViolations(noor);
    await screenshot(noor, testInfo, 'reset-voorgesteld');

    // She withdraws it before anyone confirms.
    await row.getByRole('button', { name: 'Acties voor Sam Proef' }).click();
    await noor.getByRole('menuitem', { name: 'Voorstel voor reset intrekken' }).click();
    await expect(row.getByText('Reset voorgesteld')).toHaveCount(0);
    await expectNoAxeViolations(noor);
});

test('the penningmeester requires a hardware security key for every role', async ({ page }, testInfo) => {
    test.setTimeout(120_000);
    await signInAsPenningmeester(page, testInfo);

    await page.goto('/settings/users');
    const requirement = page.getByRole('switch', { name: 'Hardwaresleutel voor elke rol' });
    await expect(requirement).not.toBeChecked();
    await requirement.click();
    await expect(requirement).toBeChecked();
    await page.reload();
    await expect(requirement).toBeChecked();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'hardwaresleutel-verplicht');

    await page.goto('/account/passkeys');
    await expect(page.getByText('Alleen op dit apparaat')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'passkeys-zonder-back-up');
});

test('the penningmeester records a bestuurswissel and hands a role account over to a new person', async ({
    page,
    browser,
}, testInfo) => {
    test.setTimeout(180_000);
    const { vereniging, link } = invite(testInfo);
    await authenticator(page, { transport: 'internal' });
    await page.goto(link);
    await page.getByRole('button', { name: 'Passkey aanmaken' }).click();
    await page.getByRole('button', { name: 'Downloaden' }).click();
    await page.getByRole('button', { name: 'Verder naar OpenCash' }).click();
    await page.goto('/settings/users');

    // One person with access: a warning, never a block.
    const warning = page.getByText(
        'Geef minstens twee mensen toegang, bijvoorbeeld de penningmeester en de voorzitter.',
    );
    await expect(warning).toBeVisible();
    await page.getByRole('button', { name: 'Bestuurswissel' }).click();
    const wissel = page.getByRole('dialog', { name: 'Bestuurswissel vastleggen' });
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'bestuurswissel-vastleggen');
    await wissel.getByRole('button', { name: 'Vastleggen' }).click();
    await expect(wissel.getByText('Vul een geldige datum in.')).toBeVisible();
    await wissel.getByRole('button', { name: 'Datum van de ALV' }).click();
    await page.locator('[data-today]').getByRole('button').click();
    await wissel.getByRole('button', { name: 'Vastleggen' }).click();
    await expect(wissel).toBeHidden();
    await expect(page.getByText(/Bestuurswissel van de ALV van .* vastgelegd\./)).toBeVisible();
    await expect(warning).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'bestuurswissel-vastgelegd');

    const since = mailLogEnd();
    await page.getByRole('button', { name: 'Uitnodigen' }).click();
    const dialog = page.getByRole('dialog', { name: 'Iemand uitnodigen' });
    await dialog.getByLabel('Naam').fill('Noor Lid');
    await dialog.getByLabel('E-mailadres').fill('noor@example.test');
    await dialog.getByRole('combobox', { name: 'Rol' }).click();
    await page.getByRole('option', { name: 'Bestuur' }).click();
    await dialog.getByRole('button', { name: 'Uitnodigen' }).click();
    await expect(dialog).toBeHidden();

    const enrol = async (invitation: string) => {
        const person = await (await browser.newContext({ colorScheme: testInfo.project.use.colorScheme })).newPage();
        await authenticator(person, { transport: 'internal' });
        await person.goto(invitation);
        await person.getByRole('button', { name: 'Passkey aanmaken' }).click();
        await person.getByRole('button', { name: 'Downloaden' }).click();
        await person.getByRole('button', { name: 'Verder naar OpenCash' }).click();
        await expect(person.getByRole('heading', { level: 1 })).toBeVisible();
        return person;
    };
    const noor = await enrol(await queuedInvitation(vereniging, since));
    await page.reload();
    await expect(warning).toBeHidden();

    // Noor leaves the bestuur; Jesse takes over her role account.
    const row = page.getByRole('row', { name: /Noor Lid/ });
    await row.getByRole('button', { name: 'Acties voor Noor Lid' }).click();
    await page.getByRole('menuitem', { name: 'Overdragen aan een nieuwe persoon' }).click();
    const handover = page.getByRole('dialog', { name: 'Account van Noor Lid overdragen?' });
    await handover.getByLabel('Naam van de nieuwe persoon').fill('Jesse Nieuw');
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'account-overdragen');
    const again = mailLogEnd();
    await handover.getByRole('button', { name: 'Overdragen aan een nieuwe persoon' }).click();
    await expect(handover).toBeHidden();
    const jesse = page.getByRole('row', { name: /Jesse Nieuw/ });
    await expect(jesse.getByText('Uitgenodigd').filter({ visible: true })).toBeVisible();
    await expect(jesse.getByText('Bestuur').filter({ visible: true })).toBeVisible();
    await expect(page.getByRole('row', { name: /Noor Lid/ })).toHaveCount(0);
    await expectNoAxeViolations(page);

    // Noor's session ends at once; Jesse enrols an own passkey through the new invitation.
    await noor.reload();
    await expect(noor).toHaveURL(/\/sign-in/);
    await enrol(await queuedInvitation(vereniging, again));
    await page.reload();
    await expect(jesse.getByText('Uitgenodigd')).toHaveCount(0);
    await expect(jesse.getByText('Bestuur').filter({ visible: true })).toBeVisible();
});
