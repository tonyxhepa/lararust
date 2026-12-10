import { Head, Link, useForm } from '@inertiajs/react';

export default function Register() {
    const form = useForm({
        name: '',
        email: '',
        password: '',
        password_confirmation: '',
    });

    const submit = (event: React.FormEvent) => {
        event.preventDefault();
        form.post('/register', {
            onFinish: () => form.reset('password', 'password_confirmation'),
        });
    };

    return (
        <>
            <Head title="Create account · BenchLab" />
            <div className="flex min-h-screen flex-col items-center justify-center px-6 py-12">
                <div className="w-full max-w-sm space-y-6">
                    <Link
                        href="/"
                        className="flex items-center justify-center gap-2.5 text-2xl font-bold tracking-tight"
                    >
                        <img src="/benchlab.svg" alt="" width={32} height={32} className="rounded-lg shadow-xs" />
                        <span>BenchLab</span>
                    </Link>

                    <div className="bench-panel p-6">
                        <div className="mb-5">
                            <h1 className="text-lg font-semibold tracking-tight">Create an account</h1>
                            <p className="mt-1 text-xs text-[var(--muted)]">
                                Track your personal benchmark workspace across runs.
                            </p>
                        </div>

                        <form onSubmit={submit} className="space-y-4">
                            <div className="bench-field">
                                <label htmlFor="name">Name</label>
                                <input
                                    id="name"
                                    type="text"
                                    autoComplete="name"
                                    required
                                    value={form.data.name}
                                    onChange={(e) => form.setData('name', e.target.value)}
                                    placeholder="Full name"
                                />
                                {form.errors.name && <p className="bench-field-error">{form.errors.name}</p>}
                            </div>

                            <div className="bench-field">
                                <label htmlFor="email">Email address</label>
                                <input
                                    id="email"
                                    type="email"
                                    autoComplete="email"
                                    required
                                    value={form.data.email}
                                    onChange={(e) => form.setData('email', e.target.value)}
                                    placeholder="email@example.com"
                                />
                                {form.errors.email && <p className="bench-field-error">{form.errors.email}</p>}
                            </div>

                            <div className="bench-field">
                                <label htmlFor="password">Password</label>
                                <input
                                    id="password"
                                    type="password"
                                    autoComplete="new-password"
                                    required
                                    value={form.data.password}
                                    onChange={(e) => form.setData('password', e.target.value)}
                                />
                                {form.errors.password && <p className="bench-field-error">{form.errors.password}</p>}
                            </div>

                            <div className="bench-field">
                                <label htmlFor="password_confirmation">Confirm password</label>
                                <input
                                    id="password_confirmation"
                                    type="password"
                                    autoComplete="new-password"
                                    required
                                    value={form.data.password_confirmation}
                                    onChange={(e) => form.setData('password_confirmation', e.target.value)}
                                />
                            </div>

                            <button type="submit" className="bench-primary w-full" disabled={form.processing}>
                                {form.processing ? 'Creating account…' : 'Create account'}
                            </button>
                        </form>
                    </div>

                    <p className="text-center text-xs text-[var(--muted)]">
                        Already have an account?{' '}
                        <Link href="/login" className="text-link font-medium">
                            Sign in
                        </Link>
                    </p>
                </div>
            </div>
        </>
    );
}
