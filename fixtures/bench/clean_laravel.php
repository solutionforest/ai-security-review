<?php

namespace App\Http\Controllers;

use App\Http\Requests\UpdateProfileRequest;
use App\Models\User;
use Illuminate\Http\JsonResponse;
use Illuminate\Support\Facades\Gate;

class CleanProfileController extends Controller
{
    public function show(User $user): JsonResponse
    {
        Gate::authorize('view', $user);

        return response()->json([
            'id' => $user->id,
            'name' => $user->name,
        ]);
    }

    public function update(UpdateProfileRequest $request, User $user): JsonResponse
    {
        Gate::authorize('update', $user);

        $validated = $request->safe()->only(['name']);
        $user->fill($validated)->save();

        return response()->json([
            'id' => $user->id,
            'name' => $user->name,
        ]);
    }
}
