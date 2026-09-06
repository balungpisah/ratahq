# F7: book-closed refusal

Raya refuses this book-closed action before its adapter constructs or transmits a RataHQ command because the subject's Buku Amanah is closed. This directory deliberately contains no RataHQ request body and no RataHQ response body.

The end-to-end Rust test starts an authenticated, empty RataHQ authority context and confirms that `receipt-f7-book-closed` is absent (`claim-not-found`). The metadata fixes the expected contribution-submission count at zero. The fixture checker rejects any F7 `request*.json` or `response*.json` artifact and rejects any POST submission step.

This absence proof is not a simulated RataHQ refusal: the refusal belongs upstream, and RataHQ receives nothing to admit or reject.
