"use strict";
// --mutate page-error: one inline style (a CSP violation) and one uncaught error.
document.body.insertAdjacentHTML("beforeend", '<i style="color: red"></i>');
throw new Error("planted by --mutate page-error");
