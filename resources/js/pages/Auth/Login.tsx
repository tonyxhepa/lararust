import { Head, Link, useForm } from '@inertiajs/react';

export default function Login() {
    const form = useForm({
        email: '',
        password: '',
        remember: false,
    });

    const submit = (event: React.FormEvent) => {
        event.preventDefault();
        form.post('/login', {
            onFinish: () => form.reset('password'),
        });
    };

    return (
        <>
            <Head title="Sign in · BenchLab" />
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
                            <h1 className="text-lg font-semibold tracking-tight">Sign in to your account</h1>
                            <p className="mt-1 text-xs text-[var(--muted)]">
                                Enter your email and password to evaluate local and cloud models.
                            </p>
                        </div>

                        <form onSubmit={submit} className="space-y-4">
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
                                    autoComplete="current-password"
                                    required
                                    value={form.data.password}
                                    onChange={(e) => form.setData('password', e.target.value)}
                                />
                                {form.errors.password && <p className="bench-field-error">{form.errors.password}</p>}
                            </div>

                            <label className="flex items-center gap-2 text-xs text-[var(--secondary)]">
                                <input
                                    type="checkbox"
                                    checked={form.data.remember}
                                    onChange={(e) => form.setData('remember', e.target.checked)}
                                />
                                Remember me
                            </label>

                            <button type="submit" className="bench-primary w-full" disabled={form.processing}>
                                {form.processing ? 'Signing in…' : 'Sign in'}
                            </button>
                        </form>
                    </div>

                    <p className="text-center text-xs text-[var(--muted)]">
                        Don&apos;t have an account?{' '}
                        <Link href="/register" className="text-link font-medium">
                            Create an account
                        </Link>
                    </p>
                </div>
            </div>
        </>
    );
}
