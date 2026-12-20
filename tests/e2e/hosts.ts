// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

/** The public site's URL of `path`; the journeys' own base URL is the app's host (playwright.config.ts). */
export function site(path: string) {
    return `${process.env.SITE_URL}${path}`;
}

/** The app's URL of `path`, for a link the site makes to it. */
export function app(path: string) {
    return `${process.env.APP_URL}${path}`;
}
