// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

/** A synthetic Dutch IBAN at the bank `code`; an account number below ten fails the elfproef, so no real account has it. */
export function iban(number: number, code = 'TEST') {
    const bban = `${code}${String(number).padStart(10, '0')}`;
    const digits = Array.from(`${bban}NL00`, (c) => parseInt(c, 36).toString()).join('');
    const remainder = Array.from(digits, Number).reduce((rest, digit) => (rest * 10 + digit) % 97, 0);
    return `NL${String(98 - remainder).padStart(2, '0')}${bban}`;
}

/**
 * A synthetic camt.053.001.02 day statement of `account` with two booked lines on `day`, opening at
 * `opening` cents.
 */
export function statement(account: string, day = '2026-10-01', opening = 100000) {
    const entry = (cents: number, reference: string, party: string, name: string, number: number, text: string) =>
        `<Ntry><Amt Ccy="EUR">${(Math.abs(cents) / 100).toFixed(2)}</Amt><CdtDbtInd>${cents < 0 ? 'DBIT' : 'CRDT'}</CdtDbtInd>` +
        `<Sts>BOOK</Sts><BookgDt><Dt>${day}</Dt></BookgDt><ValDt><Dt>${day}</Dt></ValDt>` +
        `<AcctSvcrRef>${reference}</AcctSvcrRef><BkTxCd><Domn><Cd>PMNT</Cd><Fmly><Cd>RCDT</Cd><SubFmlyCd>ESCT</SubFmlyCd></Fmly></Domn></BkTxCd>` +
        `<NtryDtls><TxDtls><RltdPties><${party}><Nm>${name}</Nm></${party}><${party}Acct><Id><IBAN>${iban(number)}</IBAN></Id></${party}Acct></RltdPties>` +
        `<RmtInf><Ustrd>${text}</Ustrd></RmtInf></TxDtls></NtryDtls></Ntry>`;
    const balance = (code: string, cents: number, date: string) =>
        `<Bal><Tp><CdOrPrtry><Cd>${code}</Cd></CdOrPrtry></Tp><Amt Ccy="EUR">${(cents / 100).toFixed(2)}</Amt>` +
        `<CdtDbtInd>CRDT</CdtDbtInd><Dt><Dt>${date}</Dt></Dt></Bal>`;
    return (
        `<?xml version="1.0" encoding="UTF-8"?><Document xmlns="urn:iso:std:iso:20022:tech:xsd:camt.053.001.02"><BkToCstmrStmt>` +
        `<GrpHdr><MsgId>MSG-E2E</MsgId><CreDtTm>2026-10-02T06:00:00</CreDtTm></GrpHdr>` +
        `<Stmt><Id>STMT-E2E</Id><CreDtTm>2026-10-02T06:00:00</CreDtTm><Acct><Id><IBAN>${account}</IBAN></Id><Ccy>EUR</Ccy></Acct>` +
        balance('OPBD', opening, day) +
        balance('CLBD', opening + 8450, day) +
        entry(12500, 'E2E-0001', 'Dbtr', 'Synthetisch Lid', 2, 'Contributie 2026') +
        entry(-4050, 'E2E-0002', 'Cdtr', 'Synthetische Drukkerij', 3, 'Factuur 2026-017') +
        `</Stmt></BkToCstmrStmt></Document>`
    );
}
