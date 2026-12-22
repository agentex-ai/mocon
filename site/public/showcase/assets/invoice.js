function invoiceTotal(amounts, shipping) {
  return { count: amounts.length, amount: amounts.reduce((sum, amount) => sum + amount, shipping) };
}
if (typeof module !== 'undefined') module.exports = { invoiceTotal };
