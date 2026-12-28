Ubuntu 24.04.5 aarch64, Codex 0.180.0. The provider observed gpt-5.1 after an
exact-ID resume initially configured for gpt-5. The request contained the prior
turn. A separate attempt to change the provider ID on this thread produced the
native error "Cannot change this thread's model provider". The 5e18314 candidate
diagnosed that conflict before credential retrieval.
