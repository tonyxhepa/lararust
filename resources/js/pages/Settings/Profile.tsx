import { Head, Link, router, useForm, usePage } from '@inertiajs/react';

interface Props {
    profile: {
        name: string;
        email: string;
    };
}

export default function Profile({ profile }: Props) {
    const page = usePage();
    const status = typeof page.flash.status === 'string' ? page.flash.status : null;

    const form = useForm({
        name: profile.name,
        email: profile.email,
    });

    const submit = (event: React.FormEvent) => {
        event.preventDefault();
        form.patch('/settings/profile', {
            preserveScroll: true,
        });
    };

    const logout = () => {
        router.post('/logout');
    };

    return (
        <>
            <Head title="Account settings · BenchLab" />
            <div className="mx-auto max-w-xl px-6 py-10">
                <div className="mb-6 flex items-center justify-between">
                    <Link href="/" className="flex items-center gap-2.5 text-xl font-bold tracking-tight">
                        <img src="/benchlab.svg" alt="" width={28} height={28} className="rounded-lg shadow-xs" />
                        <span>BenchLab</span>
                    </Link>
                    <Link href="/" className="bench-secondary">
                        Back to workspace
                    </Link>
                </div>

                <div className="bench-panel space-y-5 p-6">
                    <div>
                        <h1 className="text-lg font-semibold tracking-tight">Profile settings</h1>
                        <p className="mt-1 text-xs text-[var(--muted)]">Update your account name and email address.</p>
                    </div>

                    {status && <p className="form-note">{status}</p>}

                    <form onSubmit={submit} className="space-y-4">
                        <div className="bench-field">
                            <label htmlFor="name">Name</label>
                            <input
                                id="name"
                                type="text"
                                required
                                value={form.data.name}
                                onChange={(e) => form.setData('name', e.target.value)}
                            />
                            {form.errors.name && <p className="bench-field-error">{form.errors.name}</p>}
                        </div>

                        <div className="bench-field">
                            <label htmlFor="email">Email address</label>
                            <input
                                id="email"
                                type="email"
                                required
                                value={form.data.email}
                                onChange={(e) => form.setData('email', e.target.value)}
                            />
                            {form.errors.email && <p className="bench-field-error">{form.errors.email}</p>}
                        </div>

                        <div className="flex items-center justify-between border-t border-[var(--line)] pt-4">
                            <button type="button" className="bench-secondary" onClick={logout}>
                                Sign out
                            </button>
                            <button type="submit" className="bench-primary" disabled={form.processing}>
                                {form.processing ? 'Saving…' : 'Save changes'}
                            </button>
                        </div>
                    </form>
                </div>
            </div>
        </>
    );
}
