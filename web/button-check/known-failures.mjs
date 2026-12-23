// Buttons that are broken today and wait for their own fix. An entry that matches no failure any
// more fails the check and must be removed.
export const KNOWN_FAILURES = [
  {
    // The pages offer purposes the contract does not have.
    control: /^\/(workbench|consumer) › .* › (Query Passport projection|Next page →)/,
    problem: /query purpose must be equal to one of the allowed values/,
  },
  {
    control: /^\/me › .* › Create presentation grant/,
    problem: /body\.purpose must be equal to one of the allowed values/,
  },
  {
    // The period is sent as two flat fields.
    control: /^\/consumer › .* › Read trust opinion/,
    problem: /must have required property 'period'/,
  },
  {
    // Every row is looked up on the onboarding route.
    control: /^\/operator › Recent Operations › Check/,
    problem: /no onboarding operation has this id/,
  },
];
