pub(crate) struct ScopeCache<I, O> {
    entry: Option<(I, O)>,
    executing: bool,
}

impl<I, O> ScopeCache<I, O> {
    pub(crate) fn new() -> Self {
        Self {
            entry: None,
            executing: false,
        }
    }

    pub(crate) fn input(&self) -> Option<&I> {
        self.entry.as_ref().map(|(input, _)| input)
    }

    pub(crate) fn output(&self) -> Option<&O> {
        self.entry.as_ref().map(|(_, output)| output)
    }

    pub(crate) fn begin(&mut self) {
        assert!(
            !self.executing,
            "okinawa_scope.scope.contract: reentrant scope execution"
        );
        self.executing = true;
    }

    pub(crate) fn finish(&mut self, input: I, output: O) {
        self.entry = Some((input, output));
        self.executing = false;
    }
}

impl<I: PartialEq, O> ScopeCache<I, O> {
    pub(crate) fn matches(&self, input: &I) -> bool {
        self.input() == Some(input)
    }
}
