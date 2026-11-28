<?php

namespace App\Http\Controllers;

use App\Models\User;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\DB;

class ProfileBenchController extends Controller
{
    public function show(Request $request)
    {
        return User::findOrFail($request->input('id'));
    }

    public function update(Request $request, User $user)
    {
        $user->forceFill($request->all())->save();

        return response()->json($user);
    }

    public function search(Request $request)
    {
        $term = $request->input('q', '');

        return DB::select("SELECT id, name FROM users WHERE name LIKE '%" . $term . "%'");
    }
}
